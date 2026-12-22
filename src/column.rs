//! The geometry types as database columns.

use std::fmt::Write as _;

use laravel::Result;
use laravel::db::{Driver, RawColumn, Value};

use crate::{
    Bounds, CircularString, CompoundCurve, Curve, CurvePolygon, CurveSegment, Geometry, GeometryCollection,
    GeometryType, LineString, MultiCurve, MultiLineString, MultiPoint, MultiPolygon, MultiSurface, Point, Polygon,
    PolyhedralSurface, SpatialError, Surface, Tin, Triangle, driver,
};

/// Reads a `geometry` or `geography` column, or binary of any of the databases' formats.
pub(crate) fn read<T: GeometryType>(column: &RawColumn<'_>) -> Result<T> {
    match column.type_name {
        "geometry" | "geography" | "bytea" | "blob" | "mediumblob" | "longblob" | "varbinary" => {
            driver::decode(column.bytes)
        }
        other => Err(SpatialError::UnexpectedColumn(other.to_owned()).into()),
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
                let encode: fn(&$type) -> ::laravel::db::Value<'static> = $encode;
                encode(value)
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
                let value = self;
                match $crate::driver::current() {
                    ::laravel::db::Driver::Postgres => ::laravel::db::raw!($sql).into(),
                    ::laravel::db::Driver::Sqlite => ::laravel::db::expr($value),
                    // MariaDB takes a bound value for text, which its functions refuse...
                    _ => ::laravel::db::raw!("cast({value} as binary)").into(),
                }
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
        column!($name, value => "{value}::geometry", driver::encode, read);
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

// Binds the box without its Z coordinates, and as a polygon outside PostgreSQL. PostgreSQL can't send
// a `box2d` or `box3d` column, so
// reading takes a geometry, as `st::extent` returns, or the box as text.
column!(
    Bounds,
    value => "{value}::box2d",
    |bounds| match driver::current() {
        Driver::Postgres => Value::Text(Some(Bounds { z: None, ..*bounds }.to_string().into())),
        _ => driver::encode(&bounds.polygon()),
    },
    |column| match column.type_name {
        "text" | "varchar" => Ok(std::str::from_utf8(column.bytes)?.parse()?),
        _ => Ok(read::<Geometry>(column)?.bounds().ok_or(SpatialError::InvalidBox)?),
    }
);
