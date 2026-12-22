#![doc = include_str!("../README.md")]

mod array;
mod bounds;
mod codec;
mod column;
mod coord;
mod driver;
mod error;
#[cfg(feature = "geo-types")]
mod geo;
mod geography;
mod geometry;
mod json;
pub mod measure;
pub mod raster;
pub mod schema;
pub mod st;

pub use array::GeometryArray;
pub use bounds::Bounds;
pub use coord::{Coord, Dimensions};
pub use error::SpatialError;
pub use geography::Geography;
pub use geometry::{
    CircularString, CompoundCurve, Curve, CurvePolygon, CurveSegment, Geometry, GeometryCollection, GeometryKind,
    GeometryType, LineString, MultiCurve, MultiLineString, MultiPoint, MultiPolygon, MultiSurface, Point, Polygon,
    PolyhedralSurface, Surface, Tin, Triangle,
};
pub use measure::{Area, Distance};
pub use raster::Raster;
pub use schema::SpatialBlueprint;
