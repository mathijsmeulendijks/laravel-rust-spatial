//! What PostGIS asks of a geometry's shape when it reads text. Well-known binary isn't checked,
//! because PostGIS stores and returns shapes that break these rules.

use super::{Node, Tree};
use crate::{Coord, GeometryKind, PostgisError};

/// Which coordinates of a ring's first and last positions PostGIS compares.
#[derive(Clone, Copy)]
enum Compare {
    Xy,
    /// X, Y, and Z if there is one.
    Xyz,
    /// The first three, of which the last can be a measure.
    FirstThree,
}

const NOT_CLOSED: &str = "a ring must end where it starts";
const SHORT_RING: &str = "a ring needs at least four positions";

pub(crate) fn check(tree: &Tree<'_>) -> Result<(), PostgisError> {
    let invalid = |reason| Err(PostgisError::InvalidShape(tree.kind, reason));
    match (&tree.node, tree.kind) {
        (Node::Coords(coords), GeometryKind::LineString) if coords.len() == 1 => {
            invalid("it needs at least two positions")
        }
        (Node::Coords(coords), GeometryKind::CircularString)
            if !coords.is_empty() && (coords.len() < 3 || coords.len().is_multiple_of(2)) =>
        {
            invalid("it needs an odd number of positions, and at least three")
        }
        (Node::Coords(_), _) => Ok(()),
        (Node::Rings(rings), GeometryKind::Triangle) if rings.len() > 1 || rings.iter().any(|ring| ring.len() != 4) => {
            invalid("it needs one ring of four positions")
        }
        (Node::Rings(rings), GeometryKind::Triangle) => check_rings(rings, tree.kind, Compare::Xyz),
        (Node::Rings(rings), kind) => check_rings(rings, kind, Compare::Xy),
        (Node::Parts(parts), kind) => {
            parts.iter().try_for_each(check)?;
            match kind {
                GeometryKind::CompoundCurve if parts.iter().any(Tree::is_empty) => invalid("a part has no positions"),
                GeometryKind::CompoundCurve if !is_continuous(parts) => {
                    invalid("each part must start where the one before it ends")
                }
                GeometryKind::CurvePolygon => parts.iter().try_for_each(check_curved_ring),
                GeometryKind::Tin | GeometryKind::PolyhedralSurface if parts.iter().any(Tree::is_empty) => {
                    invalid("a face has no positions")
                }
                GeometryKind::Tin | GeometryKind::PolyhedralSurface => {
                    parts.iter().try_for_each(|part| match &part.node {
                        Node::Rings(rings) => check_rings(rings, kind, Compare::FirstThree),
                        _ => Ok(()),
                    })
                }
                _ => Ok(()),
            }
        }
    }
}

fn check_rings(rings: &[Vec<Coord>], kind: GeometryKind, compare: Compare) -> Result<(), PostgisError> {
    rings.iter().try_for_each(|ring| {
        if ring.len() < 4 {
            return Err(PostgisError::InvalidShape(kind, SHORT_RING));
        }
        if !is_closed(ring.first(), ring.last(), compare) {
            return Err(PostgisError::InvalidShape(kind, NOT_CLOSED));
        }
        Ok(())
    })
}

fn check_curved_ring(ring: &Tree<'_>) -> Result<(), PostgisError> {
    let invalid = |reason| Err(PostgisError::InvalidShape(GeometryKind::CurvePolygon, reason));
    let compare = match &ring.node {
        Node::Coords(coords) if ring.kind == GeometryKind::LineString => {
            if coords.len() < 4 {
                return invalid(SHORT_RING);
            }
            Compare::FirstThree
        }
        _ => Compare::Xyz,
    };
    if is_closed(first(ring), last(ring), compare) {
        Ok(())
    } else {
        invalid(NOT_CLOSED)
    }
}

fn is_continuous(parts: &[Tree<'_>]) -> bool {
    parts
        .windows(2)
        .all(|pair| is_closed(last(&pair[0]), first(&pair[1]), Compare::Xy))
}

fn first<'a>(line: &'a Tree<'_>) -> Option<&'a Coord> {
    match &line.node {
        Node::Coords(coords) => coords.first(),
        Node::Parts(parts) => parts.first().and_then(first),
        Node::Rings(_) => None,
    }
}

fn last<'a>(line: &'a Tree<'_>) -> Option<&'a Coord> {
    match &line.node {
        Node::Coords(coords) => coords.last(),
        Node::Parts(parts) => parts.last().and_then(last),
        Node::Rings(_) => None,
    }
}

fn is_closed(start: Option<&Coord>, end: Option<&Coord>, compare: Compare) -> bool {
    let (Some(start), Some(end)) = (start, end) else {
        return false;
    };
    let same = |a: f64, b: f64| a.total_cmp(&b).is_eq() || a == b;
    let count = match compare {
        Compare::Xy => 2,
        Compare::Xyz => 2 + usize::from(start.z.is_some()),
        Compare::FirstThree => 3,
    };
    start
        .ordinates()
        .zip(end.ordinates())
        .take(count)
        .all(|(a, b)| same(a, b))
}
