mod any;
mod kind;
mod parts;
mod simple;

pub use any::{Curve, CurveSegment, Geometry, Surface};
pub use kind::GeometryKind;
pub use parts::{
    CompoundCurve, CurvePolygon, GeometryCollection, MultiCurve, MultiLineString, MultiPoint, MultiPolygon,
    MultiSurface, PolyhedralSurface, Tin,
};
pub use simple::{CircularString, LineString, Point, Polygon, Triangle};

use crate::codec::{Root, Tree, geojson, valid, wkb, wkt};
use crate::{Bounds, Dimensions, PostgisError};

mod sealed {
    use crate::codec::{Root, Tree};
    use crate::{Dimensions, PostgisError};

    /// What the formats need from each type. Sealed, so it can change.
    pub trait Shape: Sized {
        fn tree(&self) -> Tree<'_>;
        fn from_root(root: Root<'static>) -> Result<Self, PostgisError>;
        fn set_srid(&mut self, srid: i32);
        /// Only for an empty geometry, whose positions can't have other dimensions.
        fn set_dimensions(&mut self, dimensions: Dimensions);
        fn dimensions_of(&self) -> Dimensions;
        fn srid_of(&self) -> i32;
    }
}
pub(crate) use sealed::Shape;

/// What every geometry type can do.
///
/// ```
/// use laravel_rust_postgis::{GeometryType, LineString, Point};
///
/// let point = Point::new(4.9, 52.37).with_srid(4326);
/// assert_eq!(point.to_ewkt(), "SRID=4326;POINT (4.9 52.37)");
/// assert_eq!(Point::from_ewkb(&point.to_ewkb())?, point);
///
/// let line = LineString::from_wkt("LINESTRING (0 0, 3 4)")?;
/// assert_eq!(line.bounds().unwrap().max_y, 4.0);
/// # Ok::<_, laravel_rust_postgis::PostgisError>(())
/// ```
pub trait GeometryType: Shape + Clone + std::fmt::Debug + PartialEq + Send + Sync + 'static {
    /// The kind that a column of this type holds, or `None` when it holds several.
    const KIND: Option<GeometryKind>;

    /// The kind of this geometry.
    fn kind(&self) -> GeometryKind {
        self.tree().kind
    }

    /// The identifier of the coordinate system, or 0 when it's unknown.
    fn srid(&self) -> i32 {
        self.srid_of()
    }

    /// Set the coordinate system, such as 4326 for GPS positions. This doesn't change the
    /// coordinates; [`st::transform`](crate::st::transform) converts them.
    #[must_use]
    fn with_srid(mut self, srid: i32) -> Self {
        self.set_srid(srid);
        self
    }

    /// Which coordinates the positions have.
    fn dimensions(&self) -> Dimensions {
        self.dimensions_of()
    }

    /// Whether the geometry has no positions.
    fn is_empty(&self) -> bool {
        self.tree().is_empty()
    }

    /// The number of positions.
    fn num_coords(&self) -> usize {
        let mut count = 0;
        self.tree().each_coord(&mut |_| count += 1);
        count
    }

    /// The smallest box around the positions, or `None` for an empty geometry. A curve can reach
    /// outside it, because only its positions count.
    fn bounds(&self) -> Option<Bounds> {
        let mut bounds = None;
        self.tree().each_coord(&mut |coord| Bounds::extend(&mut bounds, coord));
        bounds
    }

    /// PostGIS's extended well-known binary, with the SRID.
    fn to_ewkb(&self) -> Vec<u8> {
        wkb::write(&self.root(), wkb::Form::Extended)
    }

    /// ISO well-known binary, which has no SRID.
    fn to_wkb(&self) -> Vec<u8> {
        wkb::write(&self.root(), wkb::Form::Iso)
    }

    /// PostGIS's extended well-known text, such as `SRID=4326;POINT (4.9 52.37)`.
    fn to_ewkt(&self) -> String {
        wkt::write(&self.root(), true)
    }

    /// Well-known text, such as `POINT (4.9 52.37)`.
    fn to_wkt(&self) -> String {
        wkt::write(&self.root(), false)
    }

    /// A GeoJSON geometry. GeoJSON has no measures, so they're left out.
    ///
    /// # Errors
    ///
    /// Returns an error for a curve, which GeoJSON doesn't have, and for a coordinate that isn't a
    /// finite number.
    fn to_geojson(&self) -> Result<serde_json::Value, PostgisError> {
        geojson::write(&self.root())
    }

    /// Read well-known binary, in the ISO or PostGIS's extended form. This doesn't check the shape,
    /// such as whether a ring is closed, because PostGIS also stores invalid ones.
    ///
    /// # Errors
    ///
    /// Returns an error when the bytes aren't valid or hold another kind of geometry.
    fn from_ewkb(bytes: &[u8]) -> Result<Self, PostgisError> {
        Self::from_root(wkb::read(bytes)?)
    }

    /// Read well-known text, with or without an SRID.
    ///
    /// # Errors
    ///
    /// Returns an error when the text or the shape isn't valid, or when it's another kind of
    /// geometry.
    fn from_wkt(text: &str) -> Result<Self, PostgisError> {
        let root = wkt::read(text)?;
        valid::check(&root.tree)?;
        Self::from_root(root)
    }

    /// Read a GeoJSON geometry. Without a `crs` member, its SRID is 4326.
    ///
    /// # Errors
    ///
    /// Returns an error when the JSON isn't a GeoJSON geometry, when the shape isn't valid, or when
    /// it's another kind.
    fn from_geojson(json: &serde_json::Value) -> Result<Self, PostgisError> {
        let root = geojson::read(json)?;
        valid::check(&root.tree)?;
        Self::from_root(root)
    }

    /// The geometry as one of any kind.
    fn into_geometry(self) -> Geometry
    where
        Geometry: From<Self>,
    {
        self.into()
    }

    #[doc(hidden)]
    fn root(&self) -> Root<'_> {
        Root {
            srid: self.srid_of(),
            dimensions: self.dimensions_of(),
            tree: self.tree(),
        }
    }
}

/// The parts' shared SRID and dimensions. A part without an SRID takes that of the others, and
/// an empty part takes the others' dimensions.
fn shared<'a, P: GeometryType + 'a>(parts: impl IntoIterator<Item = &'a P>) -> Result<(i32, Dimensions), PostgisError> {
    let (mut srid, mut dimensions, mut fallback) = (0, None, Dimensions::Xy);
    for part in parts {
        match (srid, part.srid_of()) {
            (_, 0) => {}
            (0, found) => srid = found,
            (known, found) if known != found => return Err(PostgisError::MixedSrids(known, found)),
            _ => {}
        }
        let found = part.dimensions_of();
        if part.is_empty() {
            fallback = found;
            continue;
        }
        match dimensions {
            Some(known) if known != found => return Err(PostgisError::MixedDimensions(known, found)),
            _ => dimensions = Some(found),
        }
    }

    Ok((srid, dimensions.unwrap_or(fallback)))
}

/// `shape`, unless PostGIS would refuse it.
fn checked<T: Shape>(shape: T) -> Result<T, PostgisError> {
    valid::check(&shape.tree())?;
    Ok(shape)
}

/// Every type is its extended well-known text as a string.
macro_rules! text {
    ($($name:ident),+ $(,)?) => { $(
        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&self.to_ewkt())
            }
        }

        impl std::str::FromStr for $name {
            type Err = PostgisError;

            fn from_str(text: &str) -> Result<Self, PostgisError> {
                Self::from_wkt(text)
            }
        }
    )+ };
}

text!(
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

fn wrong_shape(tree: &Tree<'_>, expected: &'static str) -> PostgisError {
    PostgisError::UnexpectedKind {
        expected,
        actual: tree.kind,
    }
}
