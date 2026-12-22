//! Geometries made of positions.

use super::{GeometryKind, GeometryType, Shape, checked, wrong_shape};
use crate::codec::{Node, Root, Tree};
use crate::coord::shared_dimensions;
use crate::{Coord, Dimensions, SpatialError};

/// A single position, which may be empty.
///
/// ```
/// use laravel_rust_spatial::{GeometryType, Point};
///
/// let point = Point::new(4.9, 52.37).with_srid(4326);
/// assert_eq!((point.x(), point.y()), (Some(4.9), Some(52.37)));
/// assert_eq!(Point::lon_lat(4.9, 52.37), point);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    srid: i32,
    dimensions: Dimensions,
    coord: Option<Coord>,
}

impl Point {
    /// A point with X and Y, without an SRID.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self::at(Coord::new(x, y))
    }

    /// A GPS position: a longitude and a latitude with SRID 4326.
    #[must_use]
    pub const fn lon_lat(longitude: f64, latitude: f64) -> Self {
        Self {
            srid: 4326,
            ..Self::new(longitude, latitude)
        }
    }

    /// A point at `coord`, which may have a Z coordinate and a measure.
    #[must_use]
    pub const fn at(coord: Coord) -> Self {
        Self {
            srid: 0,
            dimensions: coord.dimensions(),
            coord: Some(coord),
        }
    }

    /// A point without a position.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            srid: 0,
            dimensions: Dimensions::Xy,
            coord: None,
        }
    }

    /// The position, or `None` when the point is empty.
    #[must_use]
    pub const fn coord(&self) -> Option<Coord> {
        self.coord
    }

    /// The X coordinate, or longitude.
    #[must_use]
    pub fn x(&self) -> Option<f64> {
        self.coord.map(|coord| coord.x)
    }

    /// The Y coordinate, or latitude.
    #[must_use]
    pub fn y(&self) -> Option<f64> {
        self.coord.map(|coord| coord.y)
    }

    /// The Z coordinate.
    #[must_use]
    pub fn z(&self) -> Option<f64> {
        self.coord.and_then(|coord| coord.z)
    }

    /// The measure.
    #[must_use]
    pub fn m(&self) -> Option<f64> {
        self.coord.and_then(|coord| coord.m)
    }
}

impl<C: Into<Coord>> From<C> for Point {
    fn from(coord: C) -> Self {
        Self::at(coord.into())
    }
}

impl Shape for Point {
    fn tree(&self) -> Tree<'_> {
        Tree {
            kind: GeometryKind::Point,
            node: Node::Coords(self.coord.as_slice().into()),
        }
    }

    fn from_root(root: Root<'static>) -> Result<Self, SpatialError> {
        match root.tree {
            Tree {
                kind: GeometryKind::Point,
                node: Node::Coords(coords),
            } => Ok(Self {
                srid: root.srid,
                dimensions: root.dimensions,
                coord: coords.first().copied(),
            }),
            tree => Err(wrong_shape(&tree, "Point")),
        }
    }

    fn set_srid(&mut self, srid: i32) {
        self.srid = srid;
    }

    fn set_dimensions(&mut self, dimensions: Dimensions) {
        self.dimensions = dimensions;
    }

    fn dimensions_of(&self) -> Dimensions {
        self.dimensions
    }

    fn srid_of(&self) -> i32 {
        self.srid
    }
}

impl GeometryType for Point {
    const KIND: Option<GeometryKind> = Some(GeometryKind::Point);
}

/// A geometry whose field `$field` holds what the tree's `$node` holds.
macro_rules! shape {
    ($name:ident, $node:ident($field:ident)) => {
        impl Shape for $name {
            fn tree(&self) -> Tree<'_> {
                Tree {
                    kind: GeometryKind::$name,
                    node: Node::$node(self.$field.as_slice().into()),
                }
            }

            fn from_root(root: Root<'static>) -> Result<Self, SpatialError> {
                match root.tree {
                    Tree {
                        kind: GeometryKind::$name,
                        node: Node::$node($field),
                    } => Ok(Self {
                        srid: root.srid,
                        dimensions: root.dimensions,
                        $field: $field.into_owned(),
                    }),
                    tree => Err(wrong_shape(&tree, GeometryKind::$name.name())),
                }
            }

            fn set_srid(&mut self, srid: i32) {
                self.srid = srid;
            }

            fn set_dimensions(&mut self, dimensions: Dimensions) {
                self.dimensions = dimensions;
            }

            fn dimensions_of(&self) -> Dimensions {
                self.dimensions
            }

            fn srid_of(&self) -> i32 {
                self.srid
            }
        }

        impl GeometryType for $name {
            const KIND: Option<GeometryKind> = Some(GeometryKind::$name);
        }
    };
}

fn collect(coords: impl IntoIterator<Item: Into<Coord>>) -> Result<(Vec<Coord>, Dimensions), SpatialError> {
    let coords: Vec<Coord> = coords.into_iter().map(Into::into).collect();
    let dimensions = shared_dimensions(coords.iter().map(Coord::dimensions))?;
    Ok((coords, dimensions))
}

/// Positions connected by straight lines.
///
/// ```
/// use laravel_rust_spatial::LineString;
///
/// let line = LineString::new([(0.0, 0.0), (3.0, 4.0)])?;
/// assert_eq!(line.coords().len(), 2);
/// assert!(LineString::new([(0.0, 0.0)]).is_err());
/// # Ok::<_, laravel_rust_spatial::SpatialError>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineString {
    srid: i32,
    dimensions: Dimensions,
    coords: Vec<Coord>,
}

shape!(LineString, Coords(coords));

impl LineString {
    /// A line through `coords`.
    ///
    /// # Errors
    ///
    /// Returns an error for a single position, or when the positions have different dimensions.
    pub fn new(coords: impl IntoIterator<Item: Into<Coord>>) -> Result<Self, SpatialError> {
        let (coords, dimensions) = collect(coords)?;
        checked(Self {
            srid: 0,
            dimensions,
            coords,
        })
    }

    /// The positions.
    #[must_use]
    pub fn coords(&self) -> &[Coord] {
        &self.coords
    }
}

/// Positions connected by circular arcs. Each arc has a start, a position on the way, and an end,
/// which is the start of the next one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CircularString {
    srid: i32,
    dimensions: Dimensions,
    coords: Vec<Coord>,
}

shape!(CircularString, Coords(coords));

impl CircularString {
    /// The arcs through `coords`.
    ///
    /// # Errors
    ///
    /// Returns an error when the number of positions is even or one, or when they have different
    /// dimensions.
    pub fn new(coords: impl IntoIterator<Item: Into<Coord>>) -> Result<Self, SpatialError> {
        let (coords, dimensions) = collect(coords)?;
        checked(Self {
            srid: 0,
            dimensions,
            coords,
        })
    }

    /// The positions.
    #[must_use]
    pub fn coords(&self) -> &[Coord] {
        &self.coords
    }
}

/// An area with an outer ring and any number of holes.
///
/// ```
/// use laravel_rust_spatial::Polygon;
///
/// let square = Polygon::new([(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (0.0, 0.0)])?;
/// let ring = square.with_hole([(1.0, 1.0), (2.0, 1.0), (2.0, 2.0), (1.0, 1.0)])?;
/// assert_eq!(ring.holes().len(), 1);
///
/// // The last position has to be the first one...
/// assert!(Polygon::new([(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]).is_err());
/// # Ok::<_, laravel_rust_spatial::SpatialError>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Polygon {
    srid: i32,
    dimensions: Dimensions,
    rings: Vec<Vec<Coord>>,
}

shape!(Polygon, Rings(rings));

impl Polygon {
    pub(crate) fn from_box(ring: Vec<Coord>) -> Self {
        Self {
            srid: 0,
            dimensions: Dimensions::Xy,
            rings: vec![ring],
        }
    }

    /// An area inside the ring `exterior`, whose last position repeats the first.
    ///
    /// # Errors
    ///
    /// Returns an error when the ring isn't closed, has fewer than four positions, or has
    /// positions with different dimensions.
    pub fn new(exterior: impl IntoIterator<Item: Into<Coord>>) -> Result<Self, SpatialError> {
        let (ring, dimensions) = collect(exterior)?;
        checked(Self {
            srid: 0,
            dimensions,
            rings: vec![ring],
        })
    }

    /// Cut out the area inside the ring `hole`.
    ///
    /// # Errors
    ///
    /// Returns an error when the ring is invalid, as in [`new`](Self::new), when its dimensions
    /// differ from the outer ring's, or when the polygon is empty.
    pub fn with_hole(mut self, hole: impl IntoIterator<Item: Into<Coord>>) -> Result<Self, SpatialError> {
        let (ring, dimensions) = collect(hole)?;
        if self.rings.is_empty() {
            return Err(SpatialError::InvalidShape(
                GeometryKind::Polygon,
                "an empty polygon can't have holes",
            ));
        }
        if dimensions != self.dimensions {
            return Err(SpatialError::MixedDimensions(self.dimensions, dimensions));
        }
        self.rings.push(ring);
        checked(self)
    }

    /// The outer ring, which is empty for an empty polygon.
    #[must_use]
    pub fn exterior(&self) -> &[Coord] {
        self.rings.first().map_or(&[], Vec::as_slice)
    }

    /// The rings of the holes.
    #[must_use]
    pub fn holes(&self) -> &[Vec<Coord>] {
        self.rings.get(1..).unwrap_or_default()
    }

    /// The outer ring and then the holes.
    #[must_use]
    pub fn rings(&self) -> &[Vec<Coord>] {
        &self.rings
    }
}

/// A single triangle, as in a [`Tin`](crate::Tin).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Triangle {
    srid: i32,
    dimensions: Dimensions,
    rings: Vec<Vec<Coord>>,
}

shape!(Triangle, Rings(rings));

impl Triangle {
    /// The triangle with these corners.
    ///
    /// # Errors
    ///
    /// Returns an error when the corners have different dimensions.
    pub fn new(corners: [impl Into<Coord>; 3]) -> Result<Self, SpatialError> {
        let (mut ring, dimensions) = collect(corners)?;
        ring.push(ring[0]);
        Ok(Self {
            srid: 0,
            dimensions,
            rings: vec![ring],
        })
    }

    /// The corners and then the first one again, or nothing for an empty triangle.
    #[must_use]
    pub fn ring(&self) -> &[Coord] {
        self.rings.first().map_or(&[], Vec::as_slice)
    }
}
