//! What each database needs. Laravel binds a value and joins SQL together without telling which
//! database it's for, so this asks for the default connection.

use laravel::Result;
use laravel::context::Context;
use laravel::db::{self, Driver, Expr, IntoExpr, Value};

use crate::codec::{Node, Tree, wkb};
use crate::column::hex;
use crate::{Coord, Dimensions, GeometryKind, GeometryType, SpatialError};

/// The database of the default connection, which `db::using_connection` changes. Outside an
/// application there's none, and PostgreSQL has every function.
pub(crate) fn current() -> Driver {
    if Context::current().is_none() {
        return Driver::Postgres;
    }
    db::default_connection().map_or(Driver::Postgres, |connection| connection.driver())
}

pub(crate) const fn name(driver: Driver) -> &'static str {
    match driver {
        Driver::Postgres => "PostgreSQL",
        Driver::MySql => "MySQL",
        Driver::MariaDb => "MariaDB",
        Driver::Sqlite => "SQLite",
    }
}

struct Failing(SpatialError);

impl serde::Serialize for Failing {
    fn serialize<S: serde::Serializer>(&self, _: S) -> std::result::Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom(&self.0))
    }
}

/// A value that makes its query return `error` instead of running. Laravel keeps the error of a
/// JSON value that can't be serialized, which is the only one that a value can carry.
pub(crate) fn failing(error: SpatialError) -> Value<'static> {
    Value::json(Failing(error))
}

/// In place of a function that the database doesn't have.
pub(crate) fn unsupported(function: &'static str, driver: Driver) -> Expr {
    failing(SpatialError::UnsupportedFunction {
        function,
        database: name(driver),
    })
    .into_expr()
}

/// The geometry in the format that the database stores.
pub(crate) fn encode<T: GeometryType>(geometry: &T) -> Value<'static> {
    match current() {
        Driver::Postgres => Value::Text(Some(hex(&geometry.to_ewkb()).into())),
        Driver::Sqlite => Value::Binary(Some(geometry.to_ewkb().into())),
        driver @ (Driver::MySql | Driver::MariaDb) => match mysql(geometry, driver) {
            Ok(bytes) => Value::Binary(Some(bytes.into())),
            Err(what) => failing(SpatialError::UnsupportedGeometry {
                what,
                database: name(driver),
            }),
        },
    }
}

/// Text that only PostGIS reads, such as a raster or an array.
pub(crate) fn postgres_only(what: &'static str, text: impl FnOnce() -> String) -> Value<'static> {
    match current() {
        Driver::Postgres => Value::Text(Some(text().into())),
        driver => failing(SpatialError::UnsupportedGeometry {
            what,
            database: name(driver),
        }),
    }
}

/// MySQL's own format: the SRID, and then well-known binary.
fn mysql<T: GeometryType>(geometry: &T, driver: Driver) -> std::result::Result<Vec<u8>, &'static str> {
    if geometry.dimensions() != Dimensions::Xy {
        return Err("Z coordinates and measures");
    }
    let tree = geometry.tree();
    check(&tree)?;
    if driver == Driver::MySql && GEOGRAPHIC.contains(&geometry.srid()) && has_long_edge(&tree) {
        return Err("lines of more than 180 degrees of longitude, which it takes the other way around the earth");
    }
    let mut bytes = geometry.srid().to_le_bytes().to_vec();
    bytes.extend(geometry.to_wkb());
    Ok(bytes)
}

fn check(tree: &Tree<'_>) -> std::result::Result<(), &'static str> {
    if tree.kind.code() > GeometryKind::GeometryCollection.code() {
        return Err("curves and surfaces");
    }
    match &tree.node {
        Node::Parts(parts) if !parts.is_empty() => parts.iter().try_for_each(check),
        _ if tree.is_empty() => Err("empty geometries"),
        _ => Ok(()),
    }
}

/// Where EPSG has its coordinate systems in degrees.
const GEOGRAPHIC: std::ops::RangeInclusive<i32> = 4000..=4999;

fn has_long_edge(tree: &Tree<'_>) -> bool {
    const HALF_WAY: f64 = 180.0;
    let is_long = |coords: &[Coord]| coords.windows(2).any(|edge| (edge[1].x - edge[0].x).abs() > HALF_WAY);
    match &tree.node {
        Node::Coords(coords) => is_long(coords),
        Node::Rings(rings) => rings.iter().any(|ring| is_long(ring)),
        Node::Parts(parts) => parts.iter().any(has_long_edge),
    }
}

/// Reads any of the formats. MySQL's has a little-endian kind from 1 to 7 after the SRID and the
/// byte order. The extended form has an SRID or a coordinate there, which can't look like that.
pub(crate) fn decode<T: GeometryType>(bytes: &[u8]) -> Result<T> {
    match bytes.split_first_chunk() {
        Some((srid, wkb @ [1, 1..=7, 0, 0, 0, ..])) => {
            let mut root = wkb::read(wkb)?;
            root.srid = i32::from_le_bytes(*srid);
            Ok(T::from_root(root)?)
        }
        _ => Ok(T::from_ewkb(bytes)?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Geometry, Point};

    fn point_in_mysql(srid: i32) -> Vec<u8> {
        mysql(&Point::new(1.0, 2.0).with_srid(srid), Driver::MySql).unwrap()
    }

    #[test]
    fn reads_the_format_of_every_database() {
        for srid in [0, 1, 256, 257, 4326, 28992, 16_777_216] {
            let point = Point::new(1.0, 2.0).with_srid(srid);
            assert_eq!(decode::<Point>(&point_in_mysql(srid)).unwrap(), point, "{srid}");
            assert_eq!(decode::<Point>(&point.to_ewkb()).unwrap(), point, "{srid}");
        }
        for (header, srid) in [
            (vec![0, 0, 0, 0, 1], 0),
            (vec![0, 0x20, 0, 0, 1, 0, 0, 0x71, 0x40], 28992),
            (vec![0, 0x20, 0, 0, 1, 0, 0, 0, 1], 1),
        ] {
            let mut big_endian = header;
            big_endian.extend(1.0_f64.to_be_bytes());
            big_endian.extend(2.0_f64.to_be_bytes());
            assert_eq!(
                decode::<Point>(&big_endian).unwrap(),
                Point::new(1.0, 2.0).with_srid(srid)
            );
        }
    }

    #[test]
    fn mysql_refuses_what_it_cannot_store() {
        for (wkt, stored) in [
            ("GEOMETRYCOLLECTION EMPTY", false),
            ("GEOMETRYCOLLECTION(POINT(1 2),GEOMETRYCOLLECTION EMPTY)", false),
            ("GEOMETRYCOLLECTION(POINT(1 2),LINESTRING(0 0,1 1))", true),
            ("POINT EMPTY", false),
            ("MULTIPOLYGON EMPTY", false),
            ("GEOMETRYCOLLECTION(POINT EMPTY)", false),
            ("POINT Z (1 2 3)", false),
            ("CIRCULARSTRING(0 0,1 1,2 0)", false),
            ("GEOMETRYCOLLECTION(CIRCULARSTRING(0 0,1 1,2 0))", false),
        ] {
            let geometry = Geometry::from_wkt(wkt).unwrap();
            assert_eq!(mysql(&geometry, Driver::MySql).is_ok(), stored, "{wkt}");
        }
    }

    #[test]
    fn mysql_refuses_lines_around_the_other_side() {
        let world = Geometry::from_wkt("POLYGON((-180 -85,180 -85,180 85,-180 85,-180 -85))").unwrap();
        let in_degrees = world.clone().with_srid(4326);
        assert!(mysql(&in_degrees, Driver::MySql).is_err());
        assert!(mysql(&in_degrees, Driver::MariaDb).is_ok());
        assert!(mysql(&world, Driver::MySql).is_ok());
    }
}
