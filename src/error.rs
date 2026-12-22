use crate::{Dimensions, GeometryKind};

/// Why a geometry couldn't be built, read, or written.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SpatialError {
    /// The coordinates of one geometry don't all have the same dimensions.
    #[error("a geometry can't mix {0} and {1} coordinates")]
    MixedDimensions(Dimensions, Dimensions),
    /// The parts of one geometry don't all have the same SRID.
    #[error("a geometry can't mix SRID {0} and SRID {1}")]
    MixedSrids(i32, i32),
    /// The geometry is of another kind than the Rust type holds.
    #[error("expected {expected}, but the geometry is a {actual}")]
    UnexpectedKind {
        /// The kinds that the Rust type holds.
        expected: &'static str,
        /// The kind of the geometry.
        actual: GeometryKind,
    },
    /// The coordinates don't form a geometry of this kind.
    #[error("invalid {0}: {1}")]
    InvalidShape(GeometryKind, &'static str),
    /// The bytes aren't well-known binary.
    #[error("invalid WKB: {0}")]
    InvalidWkb(&'static str),
    /// The text isn't well-known text.
    #[error("invalid WKT at byte {position}: {reason}")]
    InvalidWkt {
        /// Where in the text the problem is.
        position: usize,
        /// What's wrong.
        reason: &'static str,
    },
    /// The JSON isn't a GeoJSON geometry.
    #[error("invalid GeoJSON: {0}")]
    InvalidGeoJson(&'static str),
    /// GeoJSON has no curves.
    #[error("GeoJSON has no {0}; turn it into straight lines with `st::curve_to_line`")]
    CurveInGeoJson(GeometryKind),
    /// JSON has no NaN and no infinity.
    #[error("GeoJSON can't hold a coordinate that isn't a finite number")]
    NotFinite,
    /// The text isn't a bounding box.
    #[error("invalid bounding box")]
    InvalidBox,
    /// The bytes aren't a raster.
    #[error("invalid raster: {0}")]
    InvalidRaster(&'static str),
    /// The database doesn't have the function.
    #[error("{database} has no function for `{function}`")]
    UnsupportedFunction {
        /// The function of this package.
        function: &'static str,
        /// The database.
        database: &'static str,
    },
    /// The database can't store the value.
    #[error("{database} can't store {what}")]
    UnsupportedGeometry {
        /// What it can't store.
        what: &'static str,
        /// The database.
        database: &'static str,
    },
    /// The column holds something else.
    #[error("a `{0}` column doesn't hold this type")]
    UnexpectedColumn(String),
}

/// For the conversions that can't fail.
impl From<std::convert::Infallible> for SpatialError {
    fn from(never: std::convert::Infallible) -> Self {
        match never {}
    }
}
