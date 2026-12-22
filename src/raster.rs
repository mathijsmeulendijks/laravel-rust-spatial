//! Rasters, such as elevation models and satellite images, for the `postgis_raster` extension.
//!
//! PostgreSQL can't send a `raster` column as it is, so select it with [`as_wkb`]:
//!
//! ```
//! use laravel::db::{self, col};
//! use laravel_rust_postgis::{Point, raster};
//!
//! let here = Point::new(5.0, 7.0);
//! let heights = db::table("elevations")
//!     .filter(raster::intersects(col("tile"), &here))
//!     .select([
//!         raster::as_wkb(col("tile")).alias("tile"),
//!         raster::value(col("tile"), &here).alias("height"),
//!     ]);
//! ```

use std::borrow::Cow;

use laravel::Result;
use laravel::db::{self, ColumnType, Condition, Driver, EncodedColumn, Expr, IntoExpr, RawColumn, SqlSafeStr};

use crate::PostgisError;
use crate::array::write_hex;
use crate::codec::wkb::Reader;
use crate::column::require_postgres;
use crate::st::functions;

/// The number that each cell of a band holds.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Pixels {
    /// One bit, 0 or 1 (`1BB`).
    Bit1(Vec<u8>),
    /// Two bits, 0 to 3 (`2BUI`).
    Bit2(Vec<u8>),
    /// Four bits, 0 to 15 (`4BUI`).
    Bit4(Vec<u8>),
    /// A signed byte (`8BSI`).
    I8(Vec<i8>),
    /// A byte (`8BUI`).
    U8(Vec<u8>),
    /// A signed 16-bit integer (`16BSI`).
    I16(Vec<i16>),
    /// An unsigned 16-bit integer (`16BUI`).
    U16(Vec<u16>),
    /// A signed 32-bit integer (`32BSI`).
    I32(Vec<i32>),
    /// An unsigned 32-bit integer (`32BUI`).
    U32(Vec<u32>),
    /// A 32-bit float (`32BF`).
    F32(Vec<f32>),
    /// A 64-bit float (`64BF`).
    F64(Vec<f64>),
}

/// Runs `$body` with `$cells` as the vector of any kind of pixels.
macro_rules! each_kind {
    ($pixels:expr, $cells:ident => $body:expr) => {
        match $pixels {
            Pixels::Bit1($cells) | Pixels::Bit2($cells) | Pixels::Bit4($cells) | Pixels::U8($cells) => $body,
            Pixels::I8($cells) => $body,
            Pixels::I16($cells) => $body,
            Pixels::U16($cells) => $body,
            Pixels::I32($cells) => $body,
            Pixels::U32($cells) => $body,
            Pixels::F32($cells) => $body,
            Pixels::F64($cells) => $body,
        }
    };
}

impl Pixels {
    /// The number of cells.
    #[must_use]
    pub fn len(&self) -> usize {
        each_kind!(self, cells => cells.len())
    }

    /// Whether there are no cells.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The cell at `index`, row by row.
    #[must_use]
    #[allow(clippy::useless_conversion, reason = "one of the kinds is already `f64`")]
    pub fn get(&self, index: usize) -> Option<f64> {
        each_kind!(self, cells => cells.get(index).map(|cell| f64::from(*cell)))
    }

    const fn code(&self) -> u8 {
        match self {
            Self::Bit1(_) => 0,
            Self::Bit2(_) => 1,
            Self::Bit4(_) => 2,
            Self::I8(_) => 3,
            Self::U8(_) => 4,
            Self::I16(_) => 5,
            Self::U16(_) => 6,
            Self::I32(_) => 7,
            Self::U32(_) => 8,
            Self::F32(_) => 10,
            Self::F64(_) => 11,
        }
    }

    fn write(&self, out: &mut Vec<u8>) {
        each_kind!(self, cells => cells.iter().for_each(|cell| out.extend(cell.to_le_bytes())));
    }

    /// The highest number that a cell with a few bits holds.
    const fn highest(&self) -> u8 {
        match self {
            Self::Bit1(_) => 1,
            Self::Bit2(_) => 3,
            Self::Bit4(_) => 15,
            _ => u8::MAX,
        }
    }

    /// `value` as a cell of this kind holds it, or `None` when none can.
    #[allow(clippy::cast_possible_truncation, reason = "a 32-bit float is meant")]
    fn held(&self, value: f64) -> Option<f64> {
        let (lowest, highest) = match self {
            Self::Bit1(_) | Self::Bit2(_) | Self::Bit4(_) | Self::U8(_) => (0.0, self.highest().into()),
            Self::I8(_) => (i8::MIN.into(), i8::MAX.into()),
            Self::I16(_) => (i16::MIN.into(), i16::MAX.into()),
            Self::U16(_) => (0.0, u16::MAX.into()),
            Self::I32(_) => (i32::MIN.into(), i32::MAX.into()),
            Self::U32(_) => (0.0, u32::MAX.into()),
            Self::F32(_) => {
                let held = f64::from(value as f32);
                return (held.is_finite() || !value.is_finite()).then_some(held);
            }
            Self::F64(_) => return Some(value),
        };
        (value.fract() == 0.0 && (lowest..=highest).contains(&value)).then_some(value)
    }

    /// Write `value`, which a cell of this kind can hold.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "`held` checked the value"
    )]
    fn write_one(&self, out: &mut Vec<u8>, value: f64) {
        match self {
            Self::Bit1(_) | Self::Bit2(_) | Self::Bit4(_) | Self::U8(_) => out.push(value as u8),
            Self::I8(_) => out.extend((value as i8).to_le_bytes()),
            Self::I16(_) => out.extend((value as i16).to_le_bytes()),
            Self::U16(_) => out.extend((value as u16).to_le_bytes()),
            Self::I32(_) => out.extend((value as i32).to_le_bytes()),
            Self::U32(_) => out.extend((value as u32).to_le_bytes()),
            Self::F32(_) => out.extend((value as f32).to_le_bytes()),
            Self::F64(_) => out.extend(value.to_le_bytes()),
        }
    }

    fn read(reader: &mut Reader<'_>, code: u8, count: usize) -> Result<Self, PostgisError> {
        /// Checks the size before anything allocates room for it.
        fn cells<'a, T>(
            reader: &mut Reader<'a>,
            count: usize,
            next: impl Fn(&mut Reader<'a>) -> Result<T, PostgisError>,
        ) -> Result<Vec<T>, PostgisError> {
            if count > reader.bytes.len() / size_of::<T>() {
                return Err(PostgisError::InvalidRaster("it ends too early"));
            }
            (0..count).map(|_| next(reader)).collect()
        }

        Ok(match code {
            0 => Self::Bit1(cells(reader, count, Reader::u8)?),
            1 => Self::Bit2(cells(reader, count, Reader::u8)?),
            2 => Self::Bit4(cells(reader, count, Reader::u8)?),
            3 => Self::I8(cells(reader, count, Reader::i8)?),
            4 => Self::U8(cells(reader, count, Reader::u8)?),
            5 => Self::I16(cells(reader, count, Reader::i16)?),
            6 => Self::U16(cells(reader, count, Reader::u16)?),
            7 => Self::I32(cells(reader, count, Reader::i32)?),
            8 => Self::U32(cells(reader, count, Reader::u32)?),
            10 => Self::F32(cells(reader, count, Reader::f32)?),
            11 => Self::F64(cells(reader, count, Reader::f64)?),
            _ => return Err(PostgisError::InvalidRaster("unknown kind of pixels")),
        })
    }
}

/// One layer of a [`Raster`].
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    /// The value that marks a cell without data, which a cell has to be able to hold.
    pub nodata: Option<f64>,
    /// The cells, row by row from the upper left.
    pub pixels: Pixels,
}

/// Where a raster lies, and how big its cells are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// The X coordinate of the upper left corner.
    pub upper_left_x: f64,
    /// The Y coordinate of the upper left corner.
    pub upper_left_y: f64,
    /// The width of a cell.
    pub scale_x: f64,
    /// The height of a cell, which is negative when rows go down, as they usually do.
    pub scale_y: f64,
    /// How much X changes for each row.
    pub skew_x: f64,
    /// How much Y changes for each column.
    pub skew_y: f64,
    /// The identifier of the coordinate system, or 0 when it's unknown.
    pub srid: i32,
}

/// A grid of cells with one or more bands.
///
/// ```
/// use laravel_rust_postgis::raster::{Band, Pixels, Placement, Raster};
///
/// let placement = Placement {
///     upper_left_x: 0.0,
///     upper_left_y: 2.0,
///     scale_x: 1.0,
///     scale_y: -1.0,
///     skew_x: 0.0,
///     skew_y: 0.0,
///     srid: 28992,
/// };
/// let pixels = Pixels::F32(vec![1.5, 2.5, 3.5, -9999.0]);
/// let raster = Raster::new(2, 2, placement, vec![Band { nodata: Some(-9999.0), pixels }])?;
///
/// assert_eq!(raster.value(0, 1, 0), Some(2.5));
/// assert_eq!(raster.value(0, 1, 1), None);
/// # Ok::<_, laravel_rust_postgis::PostgisError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    width: u16,
    height: u16,
    placement: Placement,
    bands: Vec<Band>,
}

const HAS_NODATA: u8 = 0b0100_0000;
const IS_OFFLINE: u8 = 0b1000_0000;

impl Raster {
    /// A raster of `width` by `height` cells.
    ///
    /// # Errors
    ///
    /// Returns an error when a band has another number of cells, or when its kind can't hold a cell's
    /// value or the value that marks a cell without data.
    pub fn new(width: u16, height: u16, placement: Placement, mut bands: Vec<Band>) -> Result<Self, PostgisError> {
        let cells = usize::from(width) * usize::from(height);
        if bands.iter().any(|band| band.pixels.len() != cells) {
            return Err(PostgisError::InvalidRaster(
                "each band needs a cell for every column and row",
            ));
        }
        if bands.len() > usize::from(u16::MAX) {
            return Err(PostgisError::InvalidRaster("it has too many bands"));
        }
        for Band { nodata, pixels } in &mut bands {
            if let Pixels::Bit1(cells) | Pixels::Bit2(cells) | Pixels::Bit4(cells) = &*pixels
                && cells.iter().any(|cell| *cell > pixels.highest())
            {
                return Err(PostgisError::InvalidRaster("a cell is too high for its kind of pixels"));
            }
            if let Some(value) = nodata {
                *value = pixels.held(*value).ok_or(PostgisError::InvalidRaster(
                    "the kind of pixels can't hold the value for no data",
                ))?;
            }
        }
        Ok(Self {
            width,
            height,
            placement,
            bands,
        })
    }

    /// The number of columns.
    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    /// The number of rows.
    #[must_use]
    pub const fn height(&self) -> u16 {
        self.height
    }

    /// Where the raster lies.
    #[must_use]
    pub const fn placement(&self) -> &Placement {
        &self.placement
    }

    /// The bands.
    #[must_use]
    pub fn bands(&self) -> &[Band] {
        &self.bands
    }

    /// The value of a cell, all counted from 0, or `None` for a cell without data or outside the
    /// raster.
    #[must_use]
    #[allow(clippy::float_cmp, reason = "a cell without data holds exactly the marker")]
    pub fn value(&self, band: usize, column: u16, row: u16) -> Option<f64> {
        if column >= self.width || row >= self.height {
            return None;
        }
        let band = self.bands.get(band)?;
        let value = band
            .pixels
            .get(usize::from(row) * usize::from(self.width) + usize::from(column))?;
        let is_nodata = band
            .nodata
            .is_some_and(|nodata| nodata == value || (nodata.is_nan() && value.is_nan()));
        (!is_nodata).then_some(value)
    }

    /// PostGIS's raster form of well-known binary.
    #[must_use]
    pub fn to_wkb(&self) -> Vec<u8> {
        let Placement {
            upper_left_x,
            upper_left_y,
            scale_x,
            scale_y,
            skew_x,
            skew_y,
            srid,
        } = self.placement;
        let band_count = u16::try_from(self.bands.len()).unwrap_or(u16::MAX);
        let mut out = vec![1, 0, 0];
        out.extend(band_count.to_le_bytes());
        for number in [scale_x, scale_y, upper_left_x, upper_left_y, skew_x, skew_y] {
            out.extend(number.to_le_bytes());
        }
        out.extend(srid.to_le_bytes());
        out.extend(self.width.to_le_bytes());
        out.extend(self.height.to_le_bytes());
        for band in &self.bands {
            let nodata_flag = if band.nodata.is_some() { HAS_NODATA } else { 0 };
            out.push(band.pixels.code() | nodata_flag);
            band.pixels.write_one(&mut out, band.nodata.unwrap_or_default());
            band.pixels.write(&mut out);
        }
        out
    }

    /// Read PostGIS's raster form of well-known binary.
    ///
    /// # Errors
    ///
    /// Returns an error when the bytes aren't valid, or when a band's cells are in a file outside
    /// the database.
    pub fn from_wkb(bytes: &[u8]) -> Result<Self, PostgisError> {
        let mut reader = Reader { bytes, little: true };
        reader.little = match reader.u8()? {
            0 => false,
            1 => true,
            _ => return Err(PostgisError::InvalidRaster("the byte order must be 0 or 1")),
        };
        if reader.u16()? != 0 {
            return Err(PostgisError::InvalidRaster("unknown version"));
        }
        let band_count = reader.u16()?;
        let (scale_x, scale_y) = (reader.f64()?, reader.f64()?);
        let (upper_left_x, upper_left_y) = (reader.f64()?, reader.f64()?);
        let (skew_x, skew_y) = (reader.f64()?, reader.f64()?);
        let srid = reader.i32()?;
        let (width, height) = (reader.u16()?, reader.u16()?);
        let cells = usize::from(width) * usize::from(height);

        let mut bands = Vec::new();
        for _ in 0..band_count {
            let header = reader.u8()?;
            if header & IS_OFFLINE != 0 {
                return Err(PostgisError::InvalidRaster("a band is in a file outside the database"));
            }
            let code = header & 0b1111;
            let nodata = Pixels::read(&mut reader, code, 1)?.get(0);
            bands.push(Band {
                nodata: nodata.filter(|_| header & HAS_NODATA != 0),
                pixels: Pixels::read(&mut reader, code, cells)?,
            });
        }
        if !reader.bytes.is_empty() {
            return Err(PostgisError::InvalidRaster("there are bytes after the raster"));
        }

        let placement = Placement {
            upper_left_x,
            upper_left_y,
            scale_x,
            scale_y,
            skew_x,
            skew_y,
            srid,
        };
        Self::new(width, height, placement, bands)
    }
}

/// Stores the raster in a `raster` column. Select it with [`as_wkb`], which returns `bytea`.
#[db::column_type]
impl ColumnType for Raster {
    fn sql_type(driver: Driver) -> Result<Cow<'static, str>> {
        require_postgres(driver)?;
        Ok("raster".into())
    }

    fn encode(&self, driver: Driver) -> Result<EncodedColumn> {
        require_postgres(driver)?;
        let mut text = String::new();
        write_hex(&mut text, &self.to_wkb());
        Ok(EncodedColumn::Text(text))
    }

    fn decode(column: RawColumn<'_>) -> Result<Self> {
        match column.type_name() {
            "bytea" => Ok(Self::from_wkb(column.bytes())?),
            other => Err(PostgisError::UnexpectedColumn(other.to_owned()).into()),
        }
    }
}

/// The first band calculated anew with an expression such as `[rast] * 2`. It keeps its type, so a
/// value that doesn't fit in it becomes the closest one that does.
///
/// PostGIS runs the expression as SQL. That's why it has to be a literal, or `AssertSqlSafe` for
/// one that you put together from trusted parts. Never put a user's input in it.
///
/// SQL: `st_mapalgebra({raster}, null::text, {expression}::text)`
#[must_use]
pub fn map_algebra(raster: impl IntoExpr, expression: impl SqlSafeStr) -> Expr {
    let raster = raster.into_expr();
    let expression = expression.into_sql_str().as_str().to_owned();
    db::raw!("st_mapalgebra({raster}, null::text, {expression}::text)").into()
}

functions! {
    /// The raster in the form that a [`Raster`] reads.
    as_wkb(raster) = "st_asbinary({raster})";
    /// The value of the first band at a point, or NULL without data.
    value(raster, point) = "st_value({raster}, {point})";
    /// The value of a band at a point, counted from 1, or NULL without data.
    band_value(raster, band, point) = "st_value({raster}, {band}::int4, {point})";
    /// The value of the closest cell with data in the first band.
    nearest_value(raster, point) = "st_nearestvalue({raster}, {point})";
    /// Whether the geometry touches a cell with data in the first band. Uses a spatial index on
    /// `st_convexhull(raster)`.
    intersects(raster, geometry) -> Condition = "st_intersects({raster}, 1, {geometry})";
    /// The part of the raster inside a geometry.
    clip(raster, geometry) = "st_clip({raster}, {geometry})";
    /// The rows' rasters joined into one.
    union_agg(raster) = "st_union({raster})";
    /// One band, counted from 1.
    band(raster, number) = "st_band({raster}, {number}::int4)";
    /// The raster converted to another coordinate system.
    transform(raster, srid) = "st_transform({raster}, {srid}::int4)";
    /// The raster with another number of columns and rows.
    resize(raster, width, height) = "st_resize({raster}, {width}::int4, {height}::int4)";
    /// The raster with cells of another size.
    rescale(raster, size) = "st_rescale({raster}, {size}::float8)";
    /// One row for each tile of `width` by `height` cells. Use it in a select list.
    tile(raster, width, height) = "st_tile({raster}, {width}::int4, {height}::int4)";
    /// The raster with a value in every cell of the first band that a geometry covers.
    set_value(raster, geometry, value) = "st_setvalue({raster}, {geometry}, {value}::float8)";
    /// The first band with its values in classes, such as `0-10:1, 10-20:2`.
    reclass(raster, classes) = "st_reclass({raster}, {classes}::text, '8BUI'::text)";
    /// How steep the first band is, in degrees.
    slope(raster) = "st_slope({raster}, 1, '32BF'::text)";
    /// The direction in which the first band goes down, in degrees.
    aspect(raster) = "st_aspect({raster}, 1, '32BF'::text)";
    /// How the first band looks when light shines on it.
    hillshade(raster) = "st_hillshade({raster}, 1, '32BF'::text)";
    /// A geometry as a raster on the grid of `reference`.
    from_geometry(geometry, reference) = "st_asraster({geometry}, {reference}, '8BUI'::text)";
    /// The raster in a file's bytes, such as a GeoTIFF.
    from_gdal(bytes) = "st_fromgdalraster({bytes}::bytea)";

    /// The number of columns.
    width(raster) = "st_width({raster})";
    /// The number of rows.
    height(raster) = "st_height({raster})";
    /// The number of bands.
    num_bands(raster) = "st_numbands({raster})";
    /// The identifier of the coordinate system.
    srid(raster) = "st_srid({raster})";
    /// The box around the raster as a polygon.
    envelope(raster) = "st_envelope({raster})";
    /// The outline of the raster, which a spatial index works on.
    convex_hull(raster) = "st_convexhull({raster})";
    /// The outline of the cells with data in the first band.
    polygon(raster) = "st_polygon({raster})";
    /// The number of cells with data in the first band.
    count(raster) = "st_count({raster})";
    /// The sum of the first band.
    sum(raster) = "(st_summarystats({raster})).sum";
    /// The average of the first band.
    mean(raster) = "(st_summarystats({raster})).mean";
    /// The standard deviation of the first band.
    stddev(raster) = "(st_summarystats({raster})).stddev";
    /// The lowest value of the first band.
    min(raster) = "(st_summarystats({raster})).min";
    /// The highest value of the first band.
    max(raster) = "(st_summarystats({raster})).max";

    /// A PNG image. The server's administrator has to enable GDAL's drivers.
    as_png(raster) = "st_aspng({raster})";
    /// A JPEG image. The server's administrator has to enable GDAL's drivers.
    as_jpeg(raster) = "st_asjpeg({raster})";
    /// A GeoTIFF file. The server's administrator has to enable GDAL's drivers.
    as_tiff(raster) = "st_astiff({raster})";
}
