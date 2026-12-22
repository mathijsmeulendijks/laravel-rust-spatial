//! Geometries of several kinds.

use super::{
    CircularString, CompoundCurve, CurvePolygon, GeometryCollection, GeometryKind, GeometryType, LineString,
    MultiCurve, MultiLineString, MultiPoint, MultiPolygon, MultiSurface, Point, Polygon, PolyhedralSurface, Shape, Tin,
    Triangle, wrong_shape,
};
use crate::codec::{Root, Tree};
use crate::{Dimensions, PostgisError};

macro_rules! any {
    ($(#[$doc:meta])* $name:ident, $expected:literal, [$($kind:ident),+ $(,)?]) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq)]
        pub enum $name {
            $(#[doc = concat!("A [`", stringify!($kind), "`].")] $kind($kind),)+
        }

        impl Shape for $name {
            fn tree(&self) -> Tree<'_> {
                match self { $(Self::$kind(inner) => inner.tree(),)+ }
            }

            fn from_root(root: Root<'static>) -> Result<Self, PostgisError> {
                match root.tree.kind {
                    $(GeometryKind::$kind => $kind::from_root(root).map(Self::$kind),)+
                    #[allow(unreachable_patterns, reason = "a type that holds every kind has none left")]
                    _ => Err(wrong_shape(&root.tree, $expected)),
                }
            }

            fn set_srid(&mut self, srid: i32) {
                match self { $(Self::$kind(inner) => inner.set_srid(srid),)+ }
            }

            fn set_dimensions(&mut self, dimensions: Dimensions) {
                match self { $(Self::$kind(inner) => inner.set_dimensions(dimensions),)+ }
            }

            fn dimensions_of(&self) -> Dimensions {
                match self { $(Self::$kind(inner) => inner.dimensions_of(),)+ }
            }

            fn srid_of(&self) -> i32 {
                match self { $(Self::$kind(inner) => inner.srid_of(),)+ }
            }
        }

        impl GeometryType for $name {
            const KIND: Option<GeometryKind> = None;
        }

        $(
            impl From<$kind> for $name {
                fn from(inner: $kind) -> Self {
                    Self::$kind(inner)
                }
            }

            impl TryFrom<$name> for $kind {
                type Error = PostgisError;

                fn try_from(any: $name) -> Result<Self, PostgisError> {
                    match any {
                        $name::$kind(inner) => Ok(inner),
                        #[allow(unreachable_patterns, reason = "a type of one kind has none left")]
                        other => Err(wrong_shape(&other.tree(), GeometryKind::$kind.name())),
                    }
                }
            }
        )+
    };
}

any! {
    /// A geometry of any kind, for a column that isn't limited to one, or the result of a function
    /// that can return several, such as an intersection.
    ///
    /// ```
    /// use laravel_rust_postgis::{Geometry, GeometryType, Point};
    ///
    /// let geometry = Geometry::from_wkt("POINT (1 2)")?;
    /// match &geometry {
    ///     Geometry::Point(point) => assert_eq!(point.x(), Some(1.0)),
    ///     other => panic!("expected a point, not a {}", other.kind()),
    /// }
    /// let point = Point::try_from(geometry)?;
    /// # Ok::<_, laravel_rust_postgis::PostgisError>(())
    /// ```
    Geometry, "a geometry", [
        Point, LineString, Polygon, MultiPoint, MultiLineString, MultiPolygon, GeometryCollection, CircularString,
        CompoundCurve, CurvePolygon, MultiCurve, MultiSurface, PolyhedralSurface, Tin, Triangle,
    ]
}

any! {
    /// A line of any kind, as in a [`MultiCurve`] or the rings of a [`CurvePolygon`].
    Curve, "a LineString, CircularString, or CompoundCurve", [LineString, CircularString, CompoundCurve]
}

any! {
    /// A part of a [`CompoundCurve`].
    CurveSegment, "a LineString or CircularString", [LineString, CircularString]
}

any! {
    /// An area of any kind, as in a [`MultiSurface`].
    Surface, "a Polygon or CurvePolygon", [Polygon, CurvePolygon]
}
