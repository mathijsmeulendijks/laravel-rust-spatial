//! GeoJSON geometries, as RFC 7946 defines them.
//!
//! RFC 7946 has no SRID, because every position is in WGS 84. A geometry in another coordinate
//! system gets the `crs` member of the older specification, as PostGIS writes it, so that reading
//! it back returns the same geometry.

use serde_json::{Map, Value, json};

use super::{MAX_DEPTH, Node, Root, Tree};
use crate::coord::shared_dimensions;
use crate::{Coord, Dimensions, GeometryKind, PostgisError};

/// The SRID of WGS 84, which GeoJSON uses.
const WGS84: i32 = 4326;

pub(crate) fn write(root: &Root<'_>) -> Result<Value, PostgisError> {
    let mut json = write_tree(&root.tree)?;
    match root.srid {
        WGS84 => {}
        0 => {
            json.insert("crs".into(), Value::Null);
        }
        srid => {
            let crs = json!({ "type": "name", "properties": { "name": format!("EPSG:{srid}") } });
            json.insert("crs".into(), crs);
        }
    }
    Ok(Value::Object(json))
}

fn write_tree(tree: &Tree<'_>) -> Result<Map<String, Value>, PostgisError> {
    let (kind, member, value) = match &tree.node {
        Node::Parts(parts) if tree.kind == GeometryKind::GeometryCollection => {
            let geometries: Result<Vec<_>, _> = parts.iter().map(|part| write_tree(part).map(Value::Object)).collect();
            (tree.kind, "geometries", Value::Array(geometries?))
        }
        _ => {
            let kind = match tree.kind {
                GeometryKind::Triangle => GeometryKind::Polygon,
                GeometryKind::Tin | GeometryKind::PolyhedralSurface => GeometryKind::MultiPolygon,
                GeometryKind::CircularString
                | GeometryKind::CompoundCurve
                | GeometryKind::CurvePolygon
                | GeometryKind::MultiCurve
                | GeometryKind::MultiSurface => return Err(PostgisError::CurveInGeoJson(tree.kind)),
                kind => kind,
            };
            (kind, "coordinates", coordinates(tree)?)
        }
    };

    Ok(Map::from_iter([
        ("type".to_owned(), Value::from(kind.name())),
        (member.to_owned(), value),
    ]))
}

fn coordinates(tree: &Tree<'_>) -> Result<Value, PostgisError> {
    match &tree.node {
        Node::Coords(coords) if tree.kind == GeometryKind::Point => {
            coords.first().map_or_else(|| Ok(Value::Array(Vec::new())), position)
        }
        Node::Coords(coords) => coords.iter().map(position).collect(),
        Node::Rings(rings) => rings
            .iter()
            .map(|ring| ring.iter().map(position).collect::<Result<Value, _>>())
            .collect(),
        Node::Parts(parts) => parts.iter().map(coordinates).collect(),
    }
}

/// GeoJSON has no measures, so a position loses its M, as it does in PostGIS.
fn position(coord: &Coord) -> Result<Value, PostgisError> {
    [Some(coord.x), Some(coord.y), coord.z]
        .into_iter()
        .flatten()
        .map(|number| {
            serde_json::Number::from_f64(number)
                .map(Value::Number)
                .ok_or(PostgisError::NotFinite)
        })
        .collect()
}

pub(crate) fn read(json: &Value) -> Result<Root<'static>, PostgisError> {
    let srid = match json.get("crs") {
        None => WGS84,
        Some(Value::Null) => 0,
        Some(crs) => crs
            .pointer("/properties/name")
            .and_then(Value::as_str)
            .and_then(srid)
            .ok_or(PostgisError::InvalidGeoJson("the `crs` must name an EPSG code"))?,
    };
    let tree = read_tree(json, 0)?;
    let mut all = Vec::new();
    tree.each_coord(&mut |coord| all.push(coord.dimensions()));

    Ok(Root {
        srid,
        dimensions: shared_dimensions(all)?,
        tree,
    })
}

/// The code in `EPSG:28992` or `urn:ogc:def:crs:EPSG::28992`. The OGC's CRS84 is WGS 84.
fn srid(name: &str) -> Option<i32> {
    if name.ends_with(":CRS84") {
        return Some(WGS84);
    }
    name.contains("EPSG:")
        .then(|| name.rsplit(':').next()?.parse().ok())
        .flatten()
        .filter(|srid| *srid > 0)
}

fn read_tree(json: &Value, depth: usize) -> Result<Tree<'static>, PostgisError> {
    if depth > MAX_DEPTH {
        return Err(PostgisError::InvalidGeoJson("collections nest too deep"));
    }
    let name = json
        .get("type")
        .and_then(Value::as_str)
        .ok_or(PostgisError::InvalidGeoJson("it has no `type`"))?;
    let kind = GeometryKind::ALL
        .iter()
        .copied()
        .take_while(|kind| *kind != GeometryKind::CircularString)
        .find(|kind| kind.name() == name)
        .ok_or(PostgisError::InvalidGeoJson("the `type` must be a geometry's"))?;
    if kind == GeometryKind::GeometryCollection {
        let parts: Result<Vec<_>, _> = array(json.get("geometries"))?
            .iter()
            .map(|part| read_tree(part, depth + 1))
            .collect();
        return Ok(Tree {
            kind,
            node: Node::Parts(parts?),
        });
    }

    read_coordinates(kind, json.get("coordinates"))
}

fn read_coordinates(kind: GeometryKind, json: Option<&Value>) -> Result<Tree<'static>, PostgisError> {
    let items = array(json)?;
    let node = match kind {
        GeometryKind::Point if items.is_empty() => Node::Coords(Vec::new().into()),
        GeometryKind::Point => Node::Coords(vec![read_position(items)?].into()),
        GeometryKind::LineString => Node::Coords(read_positions(items)?.into()),
        GeometryKind::Polygon => {
            let rings: Result<Vec<_>, _> = items.iter().map(|ring| read_positions(array(Some(ring))?)).collect();
            Node::Rings(rings?.into())
        }
        _ => {
            let part = kind
                .default_part()
                .ok_or(PostgisError::InvalidGeoJson("the `type` must be a geometry's"))?;
            let parts: Result<Vec<_>, _> = items.iter().map(|item| read_coordinates(part, Some(item))).collect();
            Node::Parts(parts?)
        }
    };

    Ok(Tree { kind, node })
}

fn array(json: Option<&Value>) -> Result<&Vec<Value>, PostgisError> {
    json.and_then(Value::as_array)
        .ok_or(PostgisError::InvalidGeoJson("expected an array"))
}

fn read_positions(items: &[Value]) -> Result<Vec<Coord>, PostgisError> {
    items.iter().map(|item| read_position(array(Some(item))?)).collect()
}

/// RFC 7946 tells readers to ignore what follows the third number.
fn read_position(numbers: &[Value]) -> Result<Coord, PostgisError> {
    let mut numbers = numbers.iter();
    let dimensions = Dimensions::new(numbers.len() > 2, false);
    Coord::read(dimensions, || {
        numbers
            .next()
            .and_then(Value::as_f64)
            .ok_or(PostgisError::InvalidGeoJson("a position has two or three numbers"))
    })
}
