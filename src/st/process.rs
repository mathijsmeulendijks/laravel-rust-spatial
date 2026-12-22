//! New geometries from others.

use super::*;

functions! {
    /// The part that the geometries share.
    intersection(left, right) = "st_intersection({left}, {right})" on [mysql], mariadb = "st_geomfromwkb(st_asbinary(st_intersection({left}, {right})), if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), st_srid({left})))";
    /// The part of `left` that `right` doesn't cover.
    difference(left, right) = "st_difference({left}, {right})", mysql = "if(st_srid({left}) = st_srid({right}), st_srid(st_difference(st_srid({left}, 0), st_srid({right}, 0)), st_srid({left})), st_difference({left}, {right}))";
    /// The parts that only one of the geometries covers.
    sym_difference(left, right) = "st_symdifference({left}, {right})", mysql = "if(st_srid({left}) = st_srid({right}), st_srid(st_symdifference(st_srid({left}, 0), st_srid({right}, 0)), st_srid({left})), st_symdifference({left}, {right}))";
    /// Two geometries joined into one. [`union_agg`] joins the geometries of several rows.
    union(left, right) = "st_union({left}, {right})", mysql = "if(st_srid({left}) = st_srid({right}), st_srid(st_union(st_srid({left}, 0), st_srid({right}, 0)), st_srid({left})), st_union({left}, {right}))";
    /// The parts of one geometry joined.
    unary_union(geometry) = "st_unaryunion({geometry})";
    /// Two geometries in one collection, as they are. [`collect_agg`] collects several rows.
    collect(left, right) = "st_collect({left}, {right})";
    /// The part of a geometry inside a box, which is fast but can be invalid.
    clip_by_box(geometry, bounds) = "st_clipbybox2d({geometry}, {bounds}::box2d)";
    /// The geometry cut into parts by a line, or a line cut by a point or an area.
    split(geometry, blade) = "st_split({geometry}, {blade})";
    /// One row for each part with at most `max_vertices` positions, which makes big shapes faster to
    /// search. Use it in a select list.
    subdivide(geometry, max_vertices) = "st_subdivide({geometry}, {max_vertices}::int4)";
    /// The paths that two lines share.
    shared_paths(left, right) = "st_sharedpaths({left}, {right})";

    /// The area within `radius`: in meters for geographies, and in the units of the coordinate system
    /// for geometries.
    buffer(geometry, radius) = "st_buffer({geometry}, {radius}::float8)", mysql = "st_buffer({geometry}, {radius})", mariadb = "st_geomfromwkb(st_asbinary(st_buffer({geometry}, if(st_srid({geometry}) between 4000 and 4999, exp(1000 + length('MariaDB would answer in degrees, see st::distance_on_sphere') + st_srid({geometry})), {radius}))), st_srid({geometry}))";
    /// [`buffer`] with options such as `quad_segs=4 endcap=flat join=mitre side=left`.
    buffer_with(geometry, radius, options) =
        "st_buffer({geometry}, {radius}::float8, {options}::text)";
    /// The line at `distance` to the left, or to the right when it's negative.
    offset_curve(line, distance) = "st_offsetcurve({line}, {distance}::float8)";
    /// The bounding box grown on every side.
    expand(geometry, distance) = "st_expand({geometry}, {distance}::float8)";
    /// The center of mass, which can lie outside the geometry.
    centroid(geometry) = "st_centroid({geometry})" on [mysql],
        mariadb = "if(st_dimension({geometry}) < 2, st_geomfromtext(concat(exp(1000 + length('MariaDB only has the centroid of areas') + st_srid({geometry})))), st_centroid({geometry}))";
    /// A point that's always on the geometry, such as for a label.
    point_on_surface(geometry) = "st_pointonsurface({geometry})";
    /// The point with the smallest total distance to the points of a multi-point.
    geometric_median(points) = "st_geometricmedian({points})";
    /// The smallest shape without dents around the geometry.
    convex_hull(geometry) = "st_convexhull({geometry})" on [mysql], mariadb = "st_geomfromwkb(st_asbinary(st_convexhull({geometry})), st_srid({geometry}))";
    /// A tight shape around the geometry. A `ratio` of 1 gives the convex hull, and 0 the tightest.
    concave_hull(geometry, ratio) = "st_concavehull({geometry}, {ratio}::float8)";
    /// The smallest rectangle around the geometry, at any angle.
    oriented_envelope(geometry) = "st_orientedenvelope({geometry})";
    /// The smallest circle around the geometry.
    minimum_bounding_circle(geometry) = "st_minimumboundingcircle({geometry})";
    /// The middle of the smallest circle around the geometry.
    minimum_bounding_center(geometry) = "(st_minimumboundingradius({geometry})).center";
    /// The middle of the largest circle inside the geometry.
    maximum_inscribed_circle_center(geometry) = "(st_maximuminscribedcircle({geometry})).center";
    /// The middle of the largest circle that has none of the geometry in it.
    largest_empty_circle_center(geometry) = "(st_largestemptycircle({geometry})).center";
    /// The line across the smallest gap that keeps the geometry valid.
    minimum_clearance_line(geometry) = "st_minimumclearanceline({geometry})";

    /// The position of `left` that's closest to `right`.
    closest_point(left, right) = "st_closestpoint({left}, {right})";
    /// The shortest line from `left` to `right`.
    shortest_line(left, right) = "st_shortestline({left}, {right})";
    /// The longest line from `left` to `right`.
    longest_line(left, right) = "st_longestline({left}, {right})";
    /// [`closest_point`] with Z coordinates.
    closest_point_3d(left, right) = "st_3dclosestpoint({left}, {right})";
    /// [`shortest_line`] with Z coordinates.
    shortest_line_3d(left, right) = "st_3dshortestline({left}, {right})";
    /// [`longest_line`] with Z coordinates.
    longest_line_3d(left, right) = "st_3dlongestline({left}, {right})";

    /// The geometry with fewer positions, which can become invalid.
    simplify(geometry, tolerance) = "st_simplify({geometry}, {tolerance}::float8)",
        mysql = "st_simplify({geometry}, {tolerance})";
    /// [`simplify`] that keeps shapes that are smaller than the tolerance.
    simplify_keep_collapsed(geometry, tolerance) = "st_simplify({geometry}, {tolerance}::float8, true)";
    /// The geometry with fewer positions that stays valid.
    simplify_preserve_topology(geometry, tolerance) =
        "st_simplifypreservetopology({geometry}, {tolerance}::float8)";
    /// The geometry without positions that add less than `area`.
    simplify_vw(geometry, area) = "st_simplifyvw({geometry}, {area}::float8)";
    /// A simpler outline around the polygon that keeps a `fraction` of its positions. Needs
    /// PostGIS 3.3 with GEOS 3.11.
    simplify_polygon_hull(polygon, fraction) = "st_simplifypolygonhull({polygon}, {fraction}::float8)";
    /// The geometry with the area that each position adds as its measure, to filter by
    /// [`filter_by_m`].
    set_effective_area(geometry, threshold) =
        "st_seteffectivearea({geometry}, {threshold}::float8)";
    /// The geometry without positions whose measure is below `min`.
    filter_by_m(geometry, min) = "st_filterbym({geometry}, {min}::float8)";
    /// The geometry with rounder corners.
    chaikin_smoothing(geometry, iterations) = "st_chaikinsmoothing({geometry}, {iterations}::int4)";
    /// The geometry with no segment longer than `max_length`.
    segmentize(geometry, max_length) = "st_segmentize({geometry}, {max_length}::float8)";
    /// The geometry with coordinates rounded to a grid of `size`.
    snap_to_grid(geometry, size) = "st_snaptogrid({geometry}, {size}::float8)";
    /// The geometry with positions within `tolerance` of `reference` moved onto it.
    snap(geometry, reference, tolerance) = "st_snap({geometry}, {reference}, {tolerance}::float8)";
    /// The geometry rounded to a grid of `size` that stays valid.
    reduce_precision(geometry, size) = "st_reduceprecision({geometry}, {size}::float8)";
    /// The geometry with coordinates that keep `digits` decimals and compress better.
    quantize_coordinates(geometry, digits) = "st_quantizecoordinates({geometry}, {digits}::int4)";
    /// The geometry without positions that repeat within `tolerance`.
    remove_repeated_points(geometry, tolerance) =
        "st_removerepeatedpoints({geometry}, {tolerance}::float8)";
    /// The geometry without positions that don't show in the box `bounds`. Needs PostGIS 3.5.
    remove_irrelevant_points_for_view(geometry, bounds) =
        "st_removeirrelevantpointsforview({geometry}, {bounds}::box2d)";
    /// The geometry without parts smaller than the sizes. Needs PostGIS 3.5.
    remove_small_parts(geometry, min_width, min_height) =
        "st_removesmallparts({geometry}, {min_width}::float8, {min_height}::float8)";

    /// A valid geometry with the same positions.
    make_valid(geometry) = "st_makevalid({geometry})";
    /// [`make_valid`] with options such as `method=structure keepcollapsed=false`.
    make_valid_with(geometry, options) = "st_makevalid({geometry}, {options}::text)";
    /// The geometry with its parts and positions in a fixed order, to compare.
    normalize(geometry) = "st_normalize({geometry})";
    /// The geometry with only its parts of one dimension: 1 for points, 2 for lines, and 3 for
    /// polygons.
    collection_extract(geometry, kind) = "st_collectionextract({geometry}, {kind}::int4)";
    /// The simplest kind that holds a collection's parts.
    collection_homogenize(geometry) = "st_collectionhomogenize({geometry})";
    /// Lines split where they cross.
    node(lines) = "st_node({lines})";
    /// The area that lines enclose.
    build_area(lines) = "st_buildarea({lines})";
    /// The areas that a collection of lines encloses, as a collection.
    polygonize(lines) = "st_polygonize(array[{lines}])";
    /// Triangles between the positions.
    delaunay_triangles(geometry, tolerance) =
        "st_delaunaytriangles({geometry}, {tolerance}::float8)";
    /// The polygon cut into triangles. Needs PostGIS 3.3 with GEOS 3.11.
    triangulate_polygon(polygon) = "st_triangulatepolygon({polygon})";
    /// The areas that are closest to each position.
    voronoi_polygons(geometry, tolerance) = "st_voronoipolygons({geometry}, {tolerance}::float8)";
    /// The edges between the areas that are closest to each position.
    voronoi_lines(geometry, tolerance) = "st_voronoilines({geometry}, {tolerance}::float8)";
    /// Random points in an area.
    generate_points(area, count) = "st_generatepoints({area}, {count}::int4)";
    /// Random points in an area that are the same for the same `seed`.
    generate_points_with_seed(area, count, seed) =
        "st_generatepoints({area}, {count}::int4, {seed}::int4)";
}
