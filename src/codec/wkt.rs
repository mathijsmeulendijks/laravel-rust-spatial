//! Well-known text, with the `SRID=4326;` prefix of PostGIS's extended form.

use std::fmt::Write as _;

use super::{MAX_DEPTH, Node, Root, Tree};
use crate::{Coord, Dimensions, GeometryKind, SpatialError};

pub(crate) fn write(root: &Root<'_>, with_srid: bool) -> String {
    let mut out = String::new();
    if with_srid && root.srid != 0 {
        let _ = write!(out, "SRID={};", root.srid);
    }
    write_tree(&mut out, &root.tree, root.dimensions, None);
    out
}

fn write_tree(out: &mut String, tree: &Tree<'_>, dimensions: Dimensions, parent: Option<GeometryKind>) {
    let named = parent.and_then(GeometryKind::default_part) != Some(tree.kind);
    if named {
        out.push_str(tree.kind.wkt_name());
        if dimensions != Dimensions::Xy {
            out.push(' ');
            out.push_str(dimensions.suffix());
        }
        out.push(' ');
    }
    match &tree.node {
        Node::Coords(coords) => write_list(out, coords, write_coord),
        Node::Rings(rings) => write_list(out, rings, |out, ring| write_list(out, ring, write_coord)),
        Node::Parts(parts) => {
            write_list(out, parts, |out, part| {
                write_tree(out, part, dimensions, Some(tree.kind))
            });
        }
    }
}

fn write_list<T>(out: &mut String, items: &[T], write_item: impl Fn(&mut String, &T)) {
    if items.is_empty() {
        out.push_str("EMPTY");
        return;
    }
    out.push('(');
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        write_item(out, item);
    }
    out.push(')');
}

fn write_coord(out: &mut String, coord: &Coord) {
    for (index, ordinate) in coord.ordinates().enumerate() {
        let space = if index == 0 { "" } else { " " };
        // `Display` writes every zero of `1e308`...
        let _ = match ordinate.abs() {
            1e-7..1e21 | 0.0 => write!(out, "{space}{ordinate}"),
            _ if ordinate.is_finite() => write!(out, "{space}{ordinate:e}"),
            _ => write!(out, "{space}{ordinate}"),
        };
    }
}

pub(crate) fn read(text: &str) -> Result<Root<'static>, SpatialError> {
    let mut parser = Parser {
        text,
        position: 0,
        dimensions: None,
    };
    let srid = parser.srid()?;
    let tree = parser.named(0)?;
    parser.skip_space();
    if parser.position != text.len() {
        return Err(parser.error("expected the end of the text"));
    }

    Ok(Root {
        srid,
        dimensions: parser.dimensions.unwrap_or_default(),
        tree,
    })
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
    /// Known from a name such as `POINT Z`, or else from the first position.
    dimensions: Option<Dimensions>,
}

impl Parser<'_> {
    fn error(&self, reason: &'static str) -> SpatialError {
        SpatialError::InvalidWkt {
            position: self.position,
            reason,
        }
    }

    fn rest(&self) -> &str {
        &self.text[self.position..]
    }

    fn skip_space(&mut self) {
        self.position += self.rest().len() - self.rest().trim_start().len();
    }

    fn take(&mut self, symbol: char) -> bool {
        self.skip_space();
        let found = self.rest().starts_with(symbol);
        if found {
            self.position += symbol.len_utf8();
        }
        found
    }

    fn expect(&mut self, symbol: char, reason: &'static str) -> Result<(), SpatialError> {
        if self.take(symbol) {
            Ok(())
        } else {
            Err(self.error(reason))
        }
    }

    /// The next word in uppercase, without moving past it.
    fn peek_word(&mut self) -> String {
        self.skip_space();
        self.rest()
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect::<String>()
            .to_ascii_uppercase()
    }

    fn take_word(&mut self, word: &str) -> bool {
        let found = self.peek_word() == word;
        if found {
            self.position += word.len();
        }
        found
    }

    fn srid(&mut self) -> Result<i32, SpatialError> {
        if !self.take_word("SRID") {
            return Ok(0);
        }
        self.expect('=', "expected `=` after `SRID`")?;
        let end = self
            .rest()
            .find(';')
            .ok_or_else(|| self.error("expected `;` after the SRID"))?;
        let srid = self.rest()[..end]
            .trim()
            .parse()
            .map_err(|_| self.error("the SRID must be an integer"))?;
        self.position += end + 1;
        // PostGIS also takes a negative one for an unknown coordinate system...
        Ok(i32::max(srid, 0))
    }

    fn set_dimensions(&mut self, dimensions: Dimensions) -> Result<(), SpatialError> {
        match self.dimensions {
            Some(known) if known != dimensions => Err(SpatialError::MixedDimensions(known, dimensions)),
            _ => {
                self.dimensions = Some(dimensions);
                Ok(())
            }
        }
    }

    fn named(&mut self, depth: usize) -> Result<Tree<'static>, SpatialError> {
        if depth > MAX_DEPTH {
            return Err(self.error("collections nest too deep"));
        }
        let word = self.peek_word();
        let (kind, suffix) = GeometryKind::ALL
            .iter()
            .find_map(|kind| {
                let suffix = word.strip_prefix(kind.wkt_name())?;
                matches!(suffix, "" | "Z" | "M" | "ZM").then_some((*kind, suffix.to_owned()))
            })
            .ok_or_else(|| self.error("expected the name of a geometry"))?;
        self.position += word.len();
        let suffix = if suffix.is_empty() {
            let next = self.peek_word();
            let separate = matches!(next.as_str(), "Z" | "M" | "ZM");
            if separate {
                self.position += next.len();
                next
            } else {
                suffix
            }
        } else {
            suffix
        };
        if !suffix.is_empty() {
            self.set_dimensions(Dimensions::new(suffix.contains('Z'), suffix.contains('M')))?;
        }

        self.body(kind, depth)
    }

    fn body(&mut self, kind: GeometryKind, depth: usize) -> Result<Tree<'static>, SpatialError> {
        let node = match kind {
            GeometryKind::Point => {
                let coords = self.list(Self::coord)?;
                if coords.len() > 1 {
                    return Err(self.error("a point has one position"));
                }
                Node::Coords(coords.into())
            }
            GeometryKind::LineString | GeometryKind::CircularString => Node::Coords(self.list(Self::coord)?.into()),
            GeometryKind::Polygon | GeometryKind::Triangle => {
                Node::Rings(self.list(|parser| parser.list(Self::coord))?.into())
            }
            parent => Node::Parts(self.list(|parser| parser.part(parent, depth))?),
        };

        Ok(Tree { kind, node })
    }

    fn part(&mut self, parent: GeometryKind, depth: usize) -> Result<Tree<'static>, SpatialError> {
        self.skip_space();
        let word = self.peek_word();
        if let Some(kind) = parent.default_part()
            && matches!(word.as_str(), "" | "EMPTY" | "NAN")
        {
            // `MULTIPOINT(1 2, 3 4)` leaves out the parentheses around each point...
            if kind == GeometryKind::Point && word != "EMPTY" && !self.rest().starts_with('(') {
                return Ok(Tree {
                    kind,
                    node: Node::Coords(vec![self.coord()?].into()),
                });
            }
            return self.body(kind, depth);
        }
        let start = self.position;
        let tree = self.named(depth + 1)?;
        if parent.accepts(tree.kind) != Some(true) {
            self.position = start;
            return Err(self.error("the geometry around this part can't hold it"));
        }
        Ok(tree)
    }

    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Result<T, SpatialError>) -> Result<Vec<T>, SpatialError> {
        if self.take_word("EMPTY") {
            return Ok(Vec::new());
        }
        self.expect('(', "expected `(` or `EMPTY`")?;
        let mut items = vec![item(self)?];
        while self.take(',') {
            items.push(item(self)?);
        }
        self.expect(')', "expected `,` or `)`")?;
        Ok(items)
    }

    fn coord(&mut self) -> Result<Coord, SpatialError> {
        let mut ordinates = Vec::with_capacity(4);
        while let Some(ordinate) = self.number()? {
            ordinates.push(ordinate);
        }
        let dimensions = match (ordinates.len(), self.dimensions) {
            (2, _) => Dimensions::Xy,
            (3, Some(Dimensions::Xym)) => Dimensions::Xym,
            (3, _) => Dimensions::Xyz,
            (4, _) => Dimensions::Xyzm,
            _ => return Err(self.error("a position has two to four numbers")),
        };
        self.set_dimensions(dimensions)?;
        let mut ordinates = ordinates.into_iter();
        Coord::read(dimensions, || {
            ordinates
                .next()
                .ok_or_else(|| self.error("a position has two to four numbers"))
        })
    }

    fn number(&mut self) -> Result<Option<f64>, SpatialError> {
        self.skip_space();
        let length = self
            .rest()
            .find([',', '(', ')', ' ', '\t', '\r', '\n'])
            .unwrap_or(self.rest().len());
        if length == 0 {
            return Ok(None);
        }
        let number = self.rest()[..length]
            .parse()
            .ok()
            .filter(|number: &f64| !number.is_infinite() && !self.rest().starts_with('+'))
            .ok_or_else(|| self.error("expected a number"))?;
        self.position += length;
        Ok(Some(number))
    }
}
