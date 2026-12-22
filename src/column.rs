//! The geometry types as database columns.

use std::borrow::Cow;

use laravel::Result;
use laravel::db::{self, ColumnType, Driver, EncodedColumn, RawColumn};

use crate::{
    Bounds, CircularString, CompoundCurve, Curve, CurvePolygon, CurveSegment, Geometry, GeometryCollection,
    GeometryType, LineString, MultiCurve, MultiLineString, MultiPoint, MultiPolygon, MultiSurface, Point, Polygon,
    PolyhedralSurface, PostgisError, Surface, Tin, Triangle,
};

pub(crate) fn require_postgres(driver: Driver) -> Result<()> {
    match driver {
        Driver::Postgres => Ok(()),
        other => Err(PostgisError::UnsupportedDatabase(other).into()),
    }
}

/// The type of a column that holds only geometries of type `T`, such as `geometry(Point)`.
pub(crate) fn typed_name<T: GeometryType>(base: &'static str) -> Cow<'static, str> {
    T::KIND.map_or(Cow::Borrowed(base), |kind| format!("{base}({kind})").into())
}

/// Reads a `geometry` or `geography` column, or a `bytea` column of well-known binary.
pub(crate) fn read<T: GeometryType>(column: &RawColumn<'_>) -> Result<T> {
    match column.type_name() {
        "geometry" | "geography" | "bytea" => Ok(T::from_ewkb(column.bytes())?),
        other => Err(PostgisError::UnexpectedColumn(other.to_owned()).into()),
    }
}

macro_rules! columns {
    ($($name:ident),+ $(,)?) => { $(
        /// Stores the geometry in a `geometry` column.
        #[db::column_type]
        impl ColumnType for $name {
            fn sql_type(driver: Driver) -> Result<Cow<'static, str>> {
                require_postgres(driver)?;
                Ok(typed_name::<Self>("geometry"))
            }

            fn encode(&self, driver: Driver) -> Result<EncodedColumn> {
                require_postgres(driver)?;
                Ok(EncodedColumn::Binary(self.to_ewkb()))
            }

            fn decode(column: RawColumn<'_>) -> Result<Self> {
                read(&column)
            }

            // `$1::geometry(Point)` would reject a point with a Z coordinate...
            fn bind_sql(driver: Driver, parameter: &str) -> Result<String> {
                require_postgres(driver)?;
                Ok(format!("{parameter}::geometry"))
            }
        }
    )+ };
}

columns!(
    Geometry,
    Point,
    LineString,
    Polygon,
    MultiPoint,
    MultiLineString,
    MultiPolygon,
    GeometryCollection,
    CircularString,
    CompoundCurve,
    CurvePolygon,
    MultiCurve,
    MultiSurface,
    PolyhedralSurface,
    Tin,
    Triangle,
    Curve,
    CurveSegment,
    Surface,
);

/// Binds the box as a `box2d`, without its Z coordinates. PostgreSQL can't send a `box2d` or
/// `box3d` column, so reading takes a geometry, as [`st::extent`](crate::st::extent) returns, or
/// the box as text.
#[db::column_type]
impl ColumnType for Bounds {
    fn sql_type(driver: Driver) -> Result<Cow<'static, str>> {
        require_postgres(driver)?;
        Ok("box2d".into())
    }

    fn encode(&self, driver: Driver) -> Result<EncodedColumn> {
        require_postgres(driver)?;
        Ok(EncodedColumn::Text(Self { z: None, ..*self }.to_string()))
    }

    fn decode(column: RawColumn<'_>) -> Result<Self> {
        match column.type_name() {
            "text" | "varchar" => Ok(std::str::from_utf8(column.bytes())?.parse()?),
            _ => Ok(read::<Geometry>(&column)?.bounds().ok_or(PostgisError::InvalidBox)?),
        }
    }
}
