//! Aggregates over rows, and window functions that cluster them.
//!
//! An aggregate goes with `group_by`, as `max` does. The window functions number each row's
//! cluster over the whole result.

use super::*;

functions! {
    /// The rows' geometries joined into one, without the edges between them.
    union_agg(geometry) = "st_union({geometry})";
    /// [`union_agg`] on a grid of `size`, which helps with inexact coordinates.
    union_agg_with_grid(geometry, size) = "st_union({geometry}, {size}::float8)";
    /// [`union_agg`] with less memory and more time.
    mem_union(geometry) = "st_memunion({geometry})";
    /// The rows' geometries in one collection, as they are, which is much faster than
    /// [`union_agg`].
    collect_agg(geometry) = "st_collect({geometry})" on [mysql];
    /// [`collect_agg`] with less memory and more time.
    mem_collect(geometry) = "st_memcollect({geometry})";
    /// The line through the rows' points, in the order of `order`, such as a track by time.
    /// For the other direction, use [`reverse`] on the result.
    make_line_agg(point, order) = "st_makeline({point} order by {order})";
    /// The areas that the rows' lines enclose.
    polygonize_agg(line) = "st_polygonize({line})";
    /// The union of polygons that share edges exactly and don't overlap, which is faster than
    /// [`union_agg`]. Needs PostGIS 3.4.
    coverage_union(polygon) = "st_coverageunion({polygon})";
    /// The box around all rows. Read it as [`Bounds`](crate::Bounds). It has no SRID.
    extent(geometry) = "st_extent({geometry})::geometry",
        mysql = "st_envelope(st_collect(st_srid({geometry}, 0)))",
        mariadb = "st_envelope(st_geomfromtext(concat('MULTIPOINT(', min(st_x(st_pointn(st_exteriorring(st_envelope({geometry})), 1))), ' ', min(st_y(st_pointn(st_exteriorring(st_envelope({geometry})), 1))), ',', max(st_x(st_pointn(st_exteriorring(st_envelope({geometry})), 3))), ' ', max(st_y(st_pointn(st_exteriorring(st_envelope({geometry})), 3))), ')')))";
    /// The box around all rows with Z coordinates. Read it as [`Bounds`](crate::Bounds).
    extent_3d(geometry) = "st_3dextent({geometry})::geometry";
    /// The groups of rows whose geometries touch, as a [`GeometryArray`](crate::GeometryArray).
    cluster_intersecting(geometry) = "st_clusterintersecting({geometry})";
    /// The groups of rows that are at most `distance` apart, as a
    /// [`GeometryArray`](crate::GeometryArray).
    cluster_within(geometry, distance) = "st_clusterwithin({geometry}, {distance}::float8)";

    /// The number of the row's cluster, where a cluster has at least `min_points` rows within
    /// `distance` of each other. It's NULL for a row outside them.
    cluster_dbscan(geometry, distance, min_points) =
        "st_clusterdbscan({geometry}, {distance}::float8, {min_points}::int4) over ()";
    /// The number of the row's cluster, of `count` clusters.
    cluster_kmeans(geometry, count) = "st_clusterkmeans({geometry}, {count}::int4) over ()";
    /// The number of the row's cluster, where rows in a cluster touch. Needs PostGIS 3.4.
    cluster_intersecting_win(geometry) = "st_clusterintersectingwin({geometry}) over ()";
    /// The number of the row's cluster, where rows in a cluster are at most `distance` apart. Needs
    /// PostGIS 3.4.
    cluster_within_win(geometry, distance) = "st_clusterwithinwin({geometry}, {distance}::float8) over ()";
    /// The edges where the row's polygon doesn't match its neighbors, or NULL. Needs
    /// PostGIS 3.4 with GEOS 3.12.
    coverage_invalid_edges(polygon) = "st_coverageinvalidedges({polygon}) over ()";
    /// The row's polygon with fewer positions, still matching its neighbors. Needs PostGIS 3.4
    /// with GEOS 3.12.
    coverage_simplify(polygon, tolerance) = "st_coveragesimplify({polygon}, {tolerance}::float8) over ()";
}
