//! Functions of the `postgis_sfcgal` extension for solids and advanced shapes. They need PostGIS
//! 3.5; create the extension with
//! [`create_sfcgal_extension`](crate::schema::create_sfcgal_extension).

use super::*;

functions! {
    /// The volume of a solid.
    volume(solid) = "cg_volume({solid})";
    /// The area of a surface with Z coordinates.
    area_3d(surface) = "cg_3darea({surface})";
    /// The part that solids or surfaces share.
    intersection_3d(left, right) = "cg_3dintersection({left}, {right})";
    /// The part of `left` that `right` doesn't cover.
    difference_3d(left, right) = "cg_3ddifference({left}, {right})";
    /// Two solids or surfaces joined.
    union_3d(left, right) = "cg_3dunion({left}, {right})";
    /// The rows' solids or surfaces joined.
    union_3d_agg(geometry) = "cg_3dunion({geometry})";
    /// The smallest solid without dents around the geometry.
    convex_hull_3d(geometry) = "cg_3dconvexhull({geometry})";
    /// The solid that a surface makes when it moves.
    extrude(geometry, x, y, z) = "cg_extrude({geometry}, {x}::float8, {y}::float8, {z}::float8)";
    /// A building with a roof on the polygon. Needs SFCGAL 1.5.
    extrude_straight_skeleton(polygon, roof_height, body_height) =
        "cg_extrudestraightskeleton({polygon}, {roof_height}::float8, {body_height}::float8)";
    /// The closed surface as a solid.
    make_solid(surface) = "cg_makesolid({surface})";
    /// Whether the geometry is a solid.
    is_solid(geometry) -> Condition = "cg_issolid({geometry})";
    /// Whether a surface is flat.
    is_planar(geometry) -> Condition = "cg_isplanar({geometry})";
    /// The direction of a polygon's ring: -1 for counterclockwise and 1 for clockwise.
    orientation(polygon) = "cg_orientation({polygon})";
    /// The geometry with its rings in the left-hand direction.
    force_lhr(geometry) = "cg_forcelhr({geometry})";
    /// The surface cut into triangles.
    tesselate(geometry) = "cg_tesselate({geometry})";
    /// The polygon cut into triangles.
    triangulate(polygon) = "cg_triangulate({polygon})";
    /// Triangles between the positions that keep the lines.
    constrained_delaunay_triangles(geometry) = "cg_constraineddelaunaytriangles({geometry})";
    /// The ridge lines of a roof on the polygon.
    straight_skeleton(polygon) = "cg_straightskeleton({polygon})";
    /// The center line of an area, such as a river's.
    approximate_medial_axis(polygon) = "cg_approximatemedialaxis({polygon})";
    /// The area that a polygon covers when it slides along another geometry.
    minkowski_sum(geometry, polygon) = "cg_minkowskisum({geometry}, {polygon})";
    /// A tight shape around points. Needs SFCGAL 1.4.1.
    alpha_shape(points, alpha) = "cg_alphashape({points}, {alpha}::float8)";
    /// A tight shape around points in one part. Needs SFCGAL 1.4.1.
    optimal_alpha_shape(points) = "cg_optimalalphashape({points})";
    /// The part of the polygon that's visible from a point in it. Needs SFCGAL 1.5.
    visibility(polygon, point) = "cg_visibility({polygon}, {point})";
    /// The polygon cut into few parts without dents. Needs SFCGAL 1.5.
    approx_convex_partition(polygon) = "cg_approxconvexpartition({polygon})";
    /// The polygon cut into the fewest parts without dents. Needs SFCGAL 1.5.
    optimal_convex_partition(polygon) = "cg_optimalconvexpartition({polygon})";
    /// The polygon cut into few parts without dents, by Greene's method. Needs SFCGAL 1.5.
    greene_approx_convex_partition(polygon) = "cg_greeneapproxconvexpartition({polygon})";
    /// The polygon cut into parts that a horizontal line crosses once. Needs SFCGAL 1.5.
    y_monotone_partition(polygon) = "cg_ymonotonepartition({polygon})";
}
