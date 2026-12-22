//! Geometries made of other geometries.

use super::{
    Curve, CurveSegment, Geometry, GeometryKind, GeometryType, LineString, Point, Polygon, Shape, Surface, Triangle,
    checked, shared, wrong_shape,
};
use crate::codec::{Node, Root, Tree};
use crate::{Dimensions, SpatialError};

macro_rules! multi {
    ($($(#[$doc:meta])* $name:ident($part:ident);)+) => { $(
        $(#[$doc])*
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $name {
            srid: i32,
            dimensions: Dimensions,
            parts: Vec<$part>,
        }

        impl $name {
            /// A geometry of `parts`. A part without an SRID gets that of the others.
            ///
            /// # Errors
            ///
            /// Returns an error when the parts have different SRIDs or dimensions, or don't form a
            /// valid shape.
            pub fn new(parts: impl IntoIterator<Item: Into<$part>>) -> Result<Self, SpatialError> {
                let mut parts: Vec<$part> = parts.into_iter().map(Into::into).collect();
                let (srid, dimensions) = shared(&parts)?;
                parts.iter_mut().for_each(|part| part.set_srid(srid));
                parts.iter_mut().filter(|part| part.is_empty()).for_each(|part| part.set_dimensions(dimensions));
                checked(Self { srid, dimensions, parts })
            }

            /// The parts, which have the SRID of the whole.
            #[must_use]
            pub fn parts(&self) -> &[$part] {
                &self.parts
            }

            /// The parts, which have the SRID of the whole.
            #[must_use]
            pub fn into_parts(self) -> Vec<$part> {
                self.parts
            }
        }

        impl<'a> IntoIterator for &'a $name {
            type Item = &'a $part;
            type IntoIter = std::slice::Iter<'a, $part>;

            fn into_iter(self) -> Self::IntoIter {
                self.parts.iter()
            }
        }

        impl IntoIterator for $name {
            type Item = $part;
            type IntoIter = std::vec::IntoIter<$part>;

            fn into_iter(self) -> Self::IntoIter {
                self.parts.into_iter()
            }
        }

        impl Shape for $name {
            fn tree(&self) -> Tree<'_> {
                Tree { kind: GeometryKind::$name, node: Node::Parts(self.parts.iter().map(Shape::tree).collect()) }
            }

            fn from_root(root: Root<'static>) -> Result<Self, SpatialError> {
                let Root { srid, dimensions, tree } = root;
                match tree {
                    Tree { kind: GeometryKind::$name, node: Node::Parts(parts) } => {
                        let parts: Result<Vec<_>, _> =
                            parts.into_iter().map(|tree| $part::from_root(Root { srid, dimensions, tree })).collect();
                        Ok(Self { srid, dimensions, parts: parts? })
                    }
                    tree => Err(wrong_shape(&tree, GeometryKind::$name.name())),
                }
            }

            fn set_srid(&mut self, srid: i32) {
                self.srid = srid;
                self.parts.iter_mut().for_each(|part| part.set_srid(srid));
            }

            fn set_dimensions(&mut self, dimensions: Dimensions) {
                self.dimensions = dimensions;
                self.parts.iter_mut().for_each(|part| part.set_dimensions(dimensions));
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
    )+ };
}

multi! {
    /// Several points.
    ///
    /// ```
    /// use laravel_rust_spatial::MultiPoint;
    ///
    /// let points = MultiPoint::new([(0.0, 0.0), (1.0, 1.0)])?;
    /// assert_eq!(points.parts().len(), 2);
    /// # Ok::<_, laravel_rust_spatial::SpatialError>(())
    /// ```
    MultiPoint(Point);
    /// Several line strings.
    MultiLineString(LineString);
    /// Several polygons.
    MultiPolygon(Polygon);
    /// Polygons that share edges, such as the faces of a solid.
    PolyhedralSurface(Polygon);
    /// A surface of triangles that share edges.
    Tin(Triangle);
    /// Line strings and circular strings that connect into one curve.
    CompoundCurve(CurveSegment);
    /// An area whose outer ring and holes may be curves. The parts are the rings.
    CurvePolygon(Curve);
    /// Several curves.
    MultiCurve(Curve);
    /// Several polygons and curve polygons.
    MultiSurface(Surface);
    /// Geometries of any kind.
    ///
    /// ```
    /// use laravel_rust_spatial::{Geometry, GeometryCollection, LineString, Point};
    ///
    /// let collection = GeometryCollection::new([
    ///     Geometry::from(Point::new(0.0, 0.0)),
    ///     LineString::new([(0.0, 0.0), (1.0, 1.0)])?.into(),
    /// ])?;
    /// assert_eq!(collection.parts().len(), 2);
    /// # Ok::<_, laravel_rust_spatial::SpatialError>(())
    /// ```
    GeometryCollection(Geometry);
}
