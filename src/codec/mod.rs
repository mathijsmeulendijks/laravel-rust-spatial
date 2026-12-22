//! Reading and writing geometries. Every format works on a [`Tree`], so each geometry type only
//! converts to and from that.

pub(crate) mod geojson;
pub(crate) mod valid;
pub(crate) mod wkb;
pub(crate) mod wkt;

use std::borrow::Cow;

use crate::{Coord, Dimensions, GeometryKind};

/// How deep geometry collections may nest, so hostile input can't overflow the stack.
pub(crate) const MAX_DEPTH: usize = 32;

/// A geometry with its SRID and dimensions, which its parts share.
#[derive(Clone, Debug, PartialEq)]
pub struct Root<'a> {
    pub(crate) srid: i32,
    pub(crate) dimensions: Dimensions,
    pub(crate) tree: Tree<'a>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tree<'a> {
    pub(crate) kind: GeometryKind,
    pub(crate) node: Node<'a>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node<'a> {
    /// The positions of a point, line string, or circular string. An empty point has none.
    Coords(Cow<'a, [Coord]>),
    /// The rings of a polygon or triangle.
    Rings(Cow<'a, [Vec<Coord>]>),
    Parts(Vec<Tree<'a>>),
}

impl Tree<'_> {
    pub(crate) fn is_empty(&self) -> bool {
        match &self.node {
            Node::Coords(coords) => coords.is_empty(),
            Node::Rings(rings) => rings.iter().all(Vec::is_empty),
            Node::Parts(parts) => parts.iter().all(Self::is_empty),
        }
    }

    pub(crate) fn each_coord(&self, visit: &mut impl FnMut(&Coord)) {
        match &self.node {
            Node::Coords(coords) => coords.iter().for_each(visit),
            Node::Rings(rings) => rings.iter().flatten().for_each(visit),
            Node::Parts(parts) => parts.iter().for_each(|part| part.each_coord(visit)),
        }
    }
}

impl GeometryKind {
    /// Which kinds may be a part of this one, or `None` for a kind that holds positions.
    pub(crate) const fn accepts(self, part: Self) -> Option<bool> {
        Some(match self {
            Self::Point | Self::LineString | Self::CircularString | Self::Polygon | Self::Triangle => return None,
            Self::MultiPoint => matches!(part, Self::Point),
            Self::MultiLineString => matches!(part, Self::LineString),
            Self::MultiPolygon | Self::PolyhedralSurface => matches!(part, Self::Polygon),
            Self::Tin => matches!(part, Self::Triangle),
            Self::CompoundCurve => matches!(part, Self::LineString | Self::CircularString),
            Self::CurvePolygon | Self::MultiCurve => {
                matches!(part, Self::LineString | Self::CircularString | Self::CompoundCurve)
            }
            Self::MultiSurface => matches!(part, Self::Polygon | Self::CurvePolygon),
            Self::GeometryCollection => true,
        })
    }

    /// The kind of a part that well-known text writes without a name.
    pub(crate) const fn default_part(self) -> Option<Self> {
        match self {
            Self::MultiPoint => Some(Self::Point),
            Self::MultiLineString | Self::CompoundCurve | Self::CurvePolygon | Self::MultiCurve => {
                Some(Self::LineString)
            }
            Self::MultiPolygon | Self::PolyhedralSurface | Self::MultiSurface => Some(Self::Polygon),
            Self::Tin => Some(Self::Triangle),
            _ => None,
        }
    }
}
