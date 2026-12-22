use std::fmt;

macro_rules! kinds {
    ($($(#[$doc:meta])* $kind:ident = $code:literal, $wkt:literal, $title:literal;)+) => {
        /// The kind of a geometry.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum GeometryKind {
            $($(#[$doc])* $kind,)+
        }

        impl GeometryKind {
            /// Every kind.
            pub const ALL: &'static [Self] = &[$(Self::$kind),+];

            /// The number that well-known binary gives the kind.
            #[must_use]
            pub const fn code(self) -> u32 {
                match self { $(Self::$kind => $code,)+ }
            }

            pub(crate) const fn from_code(code: u32) -> Option<Self> {
                match code { $($code => Some(Self::$kind),)+ _ => None }
            }

            /// The name in well-known text, such as `LINESTRING`.
            #[must_use]
            pub const fn wkt_name(self) -> &'static str {
                match self { $(Self::$kind => $wkt,)+ }
            }

            /// The name that a column type and GeoJSON use, such as `LineString`.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$kind => $title,)+ }
            }
        }
    };
}

kinds! {
    /// A single position.
    Point = 1, "POINT", "Point";
    /// Positions connected by straight lines.
    LineString = 2, "LINESTRING", "LineString";
    /// An area with an outer ring and any number of holes.
    Polygon = 3, "POLYGON", "Polygon";
    /// Several points.
    MultiPoint = 4, "MULTIPOINT", "MultiPoint";
    /// Several line strings.
    MultiLineString = 5, "MULTILINESTRING", "MultiLineString";
    /// Several polygons.
    MultiPolygon = 6, "MULTIPOLYGON", "MultiPolygon";
    /// Geometries of any kind.
    GeometryCollection = 7, "GEOMETRYCOLLECTION", "GeometryCollection";
    /// Positions connected by circular arcs.
    CircularString = 8, "CIRCULARSTRING", "CircularString";
    /// Connected line strings and circular strings.
    CompoundCurve = 9, "COMPOUNDCURVE", "CompoundCurve";
    /// An area whose rings may be curves.
    CurvePolygon = 10, "CURVEPOLYGON", "CurvePolygon";
    /// Several curves.
    MultiCurve = 11, "MULTICURVE", "MultiCurve";
    /// Several polygons and curve polygons.
    MultiSurface = 12, "MULTISURFACE", "MultiSurface";
    /// Polygons that share edges, such as the faces of a solid.
    PolyhedralSurface = 15, "POLYHEDRALSURFACE", "PolyhedralSurface";
    /// A triangulated surface.
    Tin = 16, "TIN", "Tin";
    /// A single triangle.
    Triangle = 17, "TRIANGLE", "Triangle";
}

impl fmt::Display for GeometryKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}
