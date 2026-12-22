//! Well-known binary, with the SRID and dimension flags of PostGIS's extended form.

use super::{MAX_DEPTH, Node, Root, Tree};
use crate::{Coord, Dimensions, GeometryKind, SpatialError};

const HAS_Z: u32 = 0x8000_0000;
const HAS_M: u32 = 0x4000_0000;
const HAS_SRID: u32 = 0x2000_0000;
const FLAGS: u32 = HAS_Z | HAS_M | HAS_SRID;
/// The byte order, the kind, and either a count or nothing.
const SMALLEST_PART: usize = 5;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Form {
    /// PostGIS's extended form.
    Extended,
    /// The ISO form, which has no SRID.
    Iso,
}

pub(crate) fn write(root: &Root<'_>, form: Form) -> Vec<u8> {
    let mut out = Vec::new();
    let srid = (form == Form::Extended && root.srid != 0).then_some(root.srid);
    write_tree(&mut out, &root.tree, root.dimensions, form, srid);
    out
}

fn write_tree(out: &mut Vec<u8>, tree: &Tree<'_>, dimensions: Dimensions, form: Form, srid: Option<i32>) {
    let (z, m) = (dimensions.has_z(), dimensions.has_m());
    let mut code = tree.kind.code();
    match form {
        Form::Extended => {
            for (set, flag) in [(z, HAS_Z), (m, HAS_M), (srid.is_some(), HAS_SRID)] {
                if set {
                    code |= flag;
                }
            }
        }
        Form::Iso => code += 1000 * u32::from(z) + 2000 * u32::from(m),
    }
    out.push(1);
    out.extend(code.to_le_bytes());
    if let Some(srid) = srid {
        out.extend(srid.to_le_bytes());
    }
    match &tree.node {
        Node::Coords(coords) if tree.kind == GeometryKind::Point => match coords.first() {
            Some(coord) => write_coord(out, coord),
            None => (0..dimensions.count()).for_each(|_| out.extend(f64::NAN.to_le_bytes())),
        },
        Node::Coords(coords) => write_coords(out, coords),
        Node::Rings(rings) => {
            write_count(out, rings.len());
            rings.iter().for_each(|ring| write_coords(out, ring));
        }
        Node::Parts(parts) => {
            write_count(out, parts.len());
            parts
                .iter()
                .for_each(|part| write_tree(out, part, dimensions, form, None));
        }
    }
}

/// PostgreSQL limits a value to 1 GB, so a count that needs more than 32 bits never reaches it.
fn write_count(out: &mut Vec<u8>, count: usize) {
    out.extend(u32::try_from(count).unwrap_or(u32::MAX).to_le_bytes());
}

fn write_coords(out: &mut Vec<u8>, coords: &[Coord]) {
    write_count(out, coords.len());
    coords.iter().for_each(|coord| write_coord(out, coord));
}

fn write_coord(out: &mut Vec<u8>, coord: &Coord) {
    coord
        .ordinates()
        .for_each(|ordinate| out.extend(ordinate.to_le_bytes()));
}

pub(crate) fn read(bytes: &[u8]) -> Result<Root<'static>, SpatialError> {
    let mut reader = Reader { bytes, little: true };
    let (tree, header) = reader.tree(0)?;
    if !reader.bytes.is_empty() {
        return Err(SpatialError::InvalidWkb("there are bytes after the geometry"));
    }

    Ok(Root {
        srid: header.srid,
        dimensions: header.dimensions,
        tree,
    })
}

struct Header {
    kind: GeometryKind,
    dimensions: Dimensions,
    srid: i32,
}

/// Reads fixed-size values from the front of `bytes`.
pub(crate) struct Reader<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) little: bool,
}

macro_rules! read_number {
    ($($name:ident: $type:ty),+) => { $(
        pub(crate) fn $name(&mut self) -> Result<$type, SpatialError> {
            let bytes = self.array()?;
            Ok(if self.little { <$type>::from_le_bytes(bytes) } else { <$type>::from_be_bytes(bytes) })
        }
    )+ };
}

impl Reader<'_> {
    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], SpatialError> {
        let (value, rest) = self
            .bytes
            .split_first_chunk()
            .ok_or(SpatialError::InvalidWkb("it ends too early"))?;
        self.bytes = rest;
        Ok(*value)
    }

    read_number!(u8: u8, i8: i8, u16: u16, i16: i16, u32: u32, i32: i32, f32: f32, f64: f64);

    fn header(&mut self) -> Result<Header, SpatialError> {
        self.little = match self.array::<1>()? {
            [0] => false,
            [1] => true,
            _ => return Err(SpatialError::InvalidWkb("the byte order must be 0 or 1")),
        };
        let code = self.u32()?;
        let plain = code & !FLAGS;
        let iso = plain / 1000;
        if iso > 3 {
            return Err(SpatialError::InvalidWkb("unknown geometry kind"));
        }
        let kind = GeometryKind::from_code(plain % 1000).ok_or(SpatialError::InvalidWkb("unknown geometry kind"))?;
        let dimensions = Dimensions::new(code & HAS_Z != 0 || iso & 1 != 0, code & HAS_M != 0 || iso & 2 != 0);
        let srid = if code & HAS_SRID == 0 { 0 } else { self.i32()? };

        Ok(Header { kind, dimensions, srid })
    }

    /// A count of items of at least `size` bytes, checked against the bytes left before anything
    /// allocates room for them.
    fn count(&mut self, size: usize) -> Result<usize, SpatialError> {
        let count = self.u32()? as usize;
        if count > self.bytes.len() / size {
            return Err(SpatialError::InvalidWkb("it ends too early"));
        }
        Ok(count)
    }

    fn tree(&mut self, depth: usize) -> Result<(Tree<'static>, Header), SpatialError> {
        if depth > MAX_DEPTH {
            return Err(SpatialError::InvalidWkb("collections nest too deep"));
        }
        let header = self.header()?;
        let node = match header.kind {
            GeometryKind::Point => {
                let coord = Coord::read(header.dimensions, || self.f64())?;
                let empty = coord.x.is_nan() && coord.y.is_nan();
                Node::Coords(if empty { Vec::new() } else { vec![coord] }.into())
            }
            GeometryKind::LineString | GeometryKind::CircularString => {
                Node::Coords(self.coords(header.dimensions)?.into())
            }
            GeometryKind::Polygon | GeometryKind::Triangle => {
                let rings: Result<Vec<_>, _> = (0..self.count(4)?).map(|_| self.coords(header.dimensions)).collect();
                Node::Rings(rings?.into())
            }
            kind => {
                let parts: Result<Vec<_>, _> = (0..self.count(SMALLEST_PART)?)
                    .map(|_| self.part(kind, &header, depth))
                    .collect();
                Node::Parts(parts?)
            }
        };

        Ok((
            Tree {
                kind: header.kind,
                node,
            },
            header,
        ))
    }

    fn part(&mut self, parent: GeometryKind, outer: &Header, depth: usize) -> Result<Tree<'static>, SpatialError> {
        let (tree, header) = self.tree(depth + 1)?;
        if header.dimensions != outer.dimensions {
            return Err(SpatialError::MixedDimensions(outer.dimensions, header.dimensions));
        }
        if parent.accepts(tree.kind) != Some(true) {
            return Err(SpatialError::InvalidWkb("a part has a kind that its parent can't hold"));
        }
        Ok(tree)
    }

    fn coords(&mut self, dimensions: Dimensions) -> Result<Vec<Coord>, SpatialError> {
        let count = self.count(dimensions.count() * 8)?;
        (0..count).map(|_| Coord::read(dimensions, || self.f64())).collect()
    }
}
