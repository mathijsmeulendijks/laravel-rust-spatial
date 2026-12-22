//! Serde support: GeoJSON, so an API response or a page's props can go to a map as they are.
//!
//! GeoJSON has no curves, so a geometry with one becomes its extended well-known text instead.
//! Reading accepts both forms.

use serde::de::Error as _;
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{
    CircularString, CompoundCurve, Curve, CurvePolygon, CurveSegment, Geography, Geometry, GeometryCollection,
    GeometryType, LineString, MultiCurve, MultiLineString, MultiPoint, MultiPolygon, MultiSurface, Point, Polygon,
    PolyhedralSurface, SpatialError, Surface, Tin, Triangle,
};

fn write<T: GeometryType, S: Serializer>(geometry: &T, serializer: S) -> Result<S::Ok, S::Error> {
    match geometry.to_geojson() {
        Ok(json) => json.serialize(serializer),
        Err(SpatialError::CurveInGeoJson(_)) => serializer.serialize_str(&geometry.to_ewkt()),
        Err(error) => Err(S::Error::custom(error)),
    }
}

fn read<'de, T: GeometryType, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error> {
    let json = serde_json::Value::deserialize(deserializer)?;
    match json.as_str() {
        Some(text) => T::from_wkt(text),
        None => T::from_geojson(&json),
    }
    .map_err(D::Error::custom)
}

macro_rules! json {
    ($($name:ident),+ $(,)?) => { $(
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                write(self, serializer)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                read(deserializer)
            }
        }
    )+ };
}

json!(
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

impl<T: GeometryType> Serialize for Geography<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        write(&**self, serializer)
    }
}

impl<'de, T: GeometryType> Deserialize<'de> for Geography<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read(deserializer).map(Self::new)
    }
}
