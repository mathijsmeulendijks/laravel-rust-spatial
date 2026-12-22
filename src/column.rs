//! The geometry types as database columns.

use std::fmt::Write as _;

use laravel::Result;
use laravel::db::RawColumn;

use crate::{
    Bounds, CircularString, CompoundCurve, Curve, CurvePolygon, CurveSegment, Geometry, GeometryCollection,
    GeometryType, LineString, MultiCurve, MultiLineString, MultiPoint, MultiPolygon, MultiSurface, Point, Polygon,
    PolyhedralSurface, PostgisError, Surface, Tin, Triangle,
};

/// Reads a `geometry` or `geography` column, or a `bytea` column of well-known binary.
pub(crate) fn read<T: GeometryType>(column: &RawColumn<'_>) -> Result<T> {
    match column.type_name {
        "geometry" | "geography" | "bytea" => Ok(T::from_ewkb(column.bytes)?),
        other => Err(PostgisError::UnexpectedColumn(other.to_owned()).into()),
    }
}

/// The hexadecimal text that PostGIS reads as the geometry or raster in `bytes`.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02X}");
    }
    text
}

/// Makes a type a model field, a query result, a bound value, and an argument of the functions in
/// [`st`](crate::st), which tell PostgreSQL its type.
macro_rules! column {
    ($(@[$($generic:tt)+])? $type:ty, $value:ident => $sql:literal, $encode:expr, $decode:expr) => {
        impl$(<$($generic)+>)? ::laravel::db::Decode for $type {
            fn decode(row: &::laravel::db::Row, index: usize) -> ::laravel::Result<Self> {
                let decode: fn(&::laravel::db::RawColumn<'_>) -> ::laravel::Result<Self> = $decode;
                decode(&row.raw(index)?)
            }
        }

        impl$(<$($generic)+>)? ::laravel::db::Nullable for $type {
            fn null() -> ::laravel::db::Value<'static> {
                ::laravel::db::Value::Text(None)
            }
        }

        impl$(<$($generic)+>)? From<&$type> for ::laravel::db::Value<'_> {
            fn from(value: &$type) -> Self {
                let encode: fn(&$type) -> String = $encode;
                Self::Text(Some(encode(value).into()))
            }
        }

        impl$(<$($generic)+>)? From<$type> for ::laravel::db::Value<'_> {
            fn from(value: $type) -> Self {
                (&value).into()
            }
        }

        impl$(<$($generic)+>)? From<&&$type> for ::laravel::db::Value<'_> {
            fn from(value: &&$type) -> Self {
                (*value).into()
            }
        }

        impl$(<$($generic)+>)? $crate::st::Argument for &$type {
            fn into_argument(self) -> ::laravel::db::Expr {
                let $value = self;
                ::laravel::db::raw!($sql).into()
            }
        }

        impl$(<$($generic)+>)? $crate::st::Argument for $type {
            fn into_argument(self) -> ::laravel::db::Expr {
                (&self).into_argument()
            }
        }
    };
}
pub(crate) use column;

macro_rules! geometries {
    ($($name:ident),+ $(,)?) => { $(
        column!($name, value => "{value}::geometry", |geometry| hex(&geometry.to_ewkb()), read);
    )+ };
}

geometries!(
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

// Binds the box without its Z coordinates. PostgreSQL can't send a `box2d` or `box3d` column, so
// reading takes a geometry, as `st::extent` returns, or the box as text.
column!(
    Bounds,
    value => "{value}::box2d",
    |bounds| Bounds { z: None, ..*bounds }.to_string(),
    |column| match column.type_name {
        "text" | "varchar" => Ok(std::str::from_utf8(column.bytes)?.parse()?),
        _ => Ok(read::<Geometry>(column)?.bounds().ok_or(PostgisError::InvalidBox)?),
    }
);
