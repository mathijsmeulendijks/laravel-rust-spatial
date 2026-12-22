//! Conversions to and from the `geo-types` crate, whose geometries have only X and Y.

use geo_types as geo;

use crate::{
    Coord, Geometry, GeometryCollection, GeometryKind, GeometryType, LineString, MultiLineString, MultiPoint,
    MultiPolygon, Point, Polygon, PostgisError,
};

impl From<geo::Coord<f64>> for Coord {
    fn from(coord: geo::Coord<f64>) -> Self {
        Self::new(coord.x, coord.y)
    }
}

impl From<Coord> for geo::Coord<f64> {
    fn from(coord: Coord) -> Self {
        Self { x: coord.x, y: coord.y }
    }
}

impl From<geo::Point<f64>> for Point {
    fn from(point: geo::Point<f64>) -> Self {
        Self::at(point.0.into())
    }
}

/// Fails for an empty point.
impl TryFrom<Point> for geo::Point<f64> {
    type Error = PostgisError;

    fn try_from(point: Point) -> Result<Self, PostgisError> {
        let coord = point
            .coord()
            .ok_or(PostgisError::InvalidShape(GeometryKind::Point, "it's empty"))?;
        Ok(Self(coord.into()))
    }
}

/// Fails for a line with one position.
impl TryFrom<geo::LineString<f64>> for LineString {
    type Error = PostgisError;

    fn try_from(line: geo::LineString<f64>) -> Result<Self, PostgisError> {
        Self::new(line.0)
    }
}

impl From<LineString> for geo::LineString<f64> {
    fn from(line: LineString) -> Self {
        Self(line.coords().iter().copied().map(Into::into).collect())
    }
}

/// Fails for a ring with fewer than four positions.
impl TryFrom<geo::Polygon<f64>> for Polygon {
    type Error = PostgisError;

    fn try_from(polygon: geo::Polygon<f64>) -> Result<Self, PostgisError> {
        let (exterior, holes) = polygon.into_inner();
        if exterior.0.is_empty() {
            return Ok(Self::default());
        }
        holes
            .into_iter()
            .try_fold(Self::new(exterior.0)?, |polygon, hole| polygon.with_hole(hole.0))
    }
}

impl From<Polygon> for geo::Polygon<f64> {
    fn from(polygon: Polygon) -> Self {
        let ring = |ring: &[Coord]| geo::LineString(ring.iter().copied().map(Into::into).collect());
        Self::new(
            ring(polygon.exterior()),
            polygon.holes().iter().map(|hole| ring(hole)).collect(),
        )
    }
}

macro_rules! multi {
    ($($name:ident($part:ident)),+) => { $(
        #[allow(clippy::needless_question_mark, reason = "some parts can't fail, and `?` converts their error")]
        impl TryFrom<geo::$name<f64>> for $name {
            type Error = PostgisError;

            fn try_from(geometry: geo::$name<f64>) -> Result<Self, PostgisError> {
                let parts: Result<Vec<$part>, PostgisError> =
                    geometry.0.into_iter().map(|part| Ok($part::try_from(part)?)).collect();
                Self::new(parts?)
            }
        }

        #[allow(clippy::needless_question_mark, reason = "some parts can't fail, and `?` converts their error")]
        impl TryFrom<$name> for geo::$name<f64> {
            type Error = PostgisError;

            fn try_from(geometry: $name) -> Result<Self, PostgisError> {
                let parts: Result<Vec<_>, PostgisError> =
                    geometry.into_iter().map(|part| Ok(geo::$part::try_from(part)?)).collect();
                Ok(Self(parts?))
            }
        }
    )+ };
}

multi!(
    MultiPoint(Point),
    MultiLineString(LineString),
    MultiPolygon(Polygon),
    GeometryCollection(Geometry)
);

/// Rectangles, triangles, and single lines become polygons and line strings.
impl TryFrom<geo::Geometry<f64>> for Geometry {
    type Error = PostgisError;

    fn try_from(geometry: geo::Geometry<f64>) -> Result<Self, PostgisError> {
        Ok(match geometry {
            geo::Geometry::Point(point) => Point::from(point).into(),
            geo::Geometry::Line(line) => LineString::new([line.start, line.end])?.into(),
            geo::Geometry::LineString(line) => LineString::try_from(line)?.into(),
            geo::Geometry::Polygon(polygon) => Polygon::try_from(polygon)?.into(),
            geo::Geometry::MultiPoint(points) => MultiPoint::try_from(points)?.into(),
            geo::Geometry::MultiLineString(lines) => MultiLineString::try_from(lines)?.into(),
            geo::Geometry::MultiPolygon(polygons) => MultiPolygon::try_from(polygons)?.into(),
            geo::Geometry::GeometryCollection(collection) => GeometryCollection::try_from(collection)?.into(),
            geo::Geometry::Rect(rect) => Polygon::try_from(rect.to_polygon())?.into(),
            geo::Geometry::Triangle(triangle) => Polygon::try_from(triangle.to_polygon())?.into(),
        })
    }
}

/// Fails for a kind that `geo-types` doesn't have, such as a curve.
impl TryFrom<Geometry> for geo::Geometry<f64> {
    type Error = PostgisError;

    fn try_from(geometry: Geometry) -> Result<Self, PostgisError> {
        Ok(match geometry {
            Geometry::Point(point) => Self::Point(point.try_into()?),
            Geometry::LineString(line) => Self::LineString(line.into()),
            Geometry::Polygon(polygon) => Self::Polygon(polygon.into()),
            Geometry::MultiPoint(points) => Self::MultiPoint(points.try_into()?),
            Geometry::MultiLineString(lines) => Self::MultiLineString(lines.try_into()?),
            Geometry::MultiPolygon(polygons) => Self::MultiPolygon(polygons.try_into()?),
            Geometry::GeometryCollection(collection) => Self::GeometryCollection(collection.try_into()?),
            other => {
                return Err(PostgisError::UnexpectedKind {
                    expected: "a kind that `geo-types` has",
                    actual: other.kind(),
                });
            }
        })
    }
}
