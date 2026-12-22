//! Coordinates, parts, and properties of a geometry.

use super::*;

functions! {
    /// The X coordinate, or longitude, of a point. Cast a geography with [`geometry`].
    x(point) = "st_x({point})" on [mariadb],
        mysql = "st_x(st_srid({point}, 0))";
    /// The Y coordinate, or latitude, of a point. Cast a geography with [`geometry`].
    y(point) = "st_y({point})" on [mariadb],
        mysql = "st_y(st_srid({point}, 0))";
    /// The Z coordinate of a point.
    z(point) = "st_z({point})";
    /// The measure of a point.
    m(point) = "st_m({point})";
    /// The lowest X coordinate.
    x_min(geometry) = "st_xmin({geometry})";
    /// The highest X coordinate.
    x_max(geometry) = "st_xmax({geometry})";
    /// The lowest Y coordinate.
    y_min(geometry) = "st_ymin({geometry})";
    /// The highest Y coordinate.
    y_max(geometry) = "st_ymax({geometry})";
    /// The lowest Z coordinate.
    z_min(geometry) = "st_zmin({geometry})";
    /// The highest Z coordinate.
    z_max(geometry) = "st_zmax({geometry})";

    /// The kind, such as `ST_Point`.
    geometry_type(geometry) = "st_geometrytype({geometry})",
        mysql = "if({geometry} is null, null, concat('ST_', case st_geometrytype({geometry}) when 'POINT' then 'Point' when 'LINESTRING' then 'LineString' when 'POLYGON' then 'Polygon' when 'MULTIPOINT' then 'MultiPoint' when 'MULTILINESTRING' then 'MultiLineString' when 'MULTIPOLYGON' then 'MultiPolygon' else 'GeometryCollection' end))",
        mariadb = "if({geometry} is null, null, concat('ST_', case st_geometrytype({geometry}) when 'POINT' then 'Point' when 'LINESTRING' then 'LineString' when 'POLYGON' then 'Polygon' when 'MULTIPOINT' then 'MultiPoint' when 'MULTILINESTRING' then 'MultiLineString' when 'MULTIPOLYGON' then 'MultiPolygon' else 'GeometryCollection' end))";
    /// The identifier of the coordinate system.
    srid(geometry) = "st_srid({geometry})" on [mysql, mariadb];
    /// The dimension of the shape: 0 for points, 1 for lines, and 2 for areas.
    dimension(geometry) = "st_dimension({geometry})" on [mysql, mariadb];
    /// The number of coordinates in each position.
    coord_dim(geometry) = "st_coorddim({geometry})::int4";
    /// The number of coordinates in each position.
    n_dims(geometry) = "st_ndims({geometry})::int4";
    /// Which coordinates positions have: 0 for XY, 1 for XYM, 2 for XYZ, and 3 for XYZM.
    zm_flag(geometry) = "st_zmflag({geometry})::int4";
    /// The number of bytes that the geometry takes.
    mem_size(geometry) = "st_memsize({geometry})";
    /// A description of the geometry's contents.
    summary(geometry) = "st_summary({geometry})";
    /// Why the geometry is invalid, or `Valid Geometry`.
    is_valid_reason(geometry) = "st_isvalidreason({geometry})";
    /// Where the geometry is invalid.
    is_valid_location(geometry) = "(st_isvaliddetail({geometry})).location";

    /// The number of positions.
    num_coords(geometry) = "st_npoints({geometry})";
    /// The number of positions in a line.
    num_points(line) = "st_numpoints({line})" on [mysql, mariadb];
    /// The number of parts.
    num_geometries(geometry) = "st_numgeometries({geometry})",
        mysql = "if({geometry} is null, null, ifnull(st_numgeometries({geometry}), 1))",
        mariadb = "if({geometry} is null, null, ifnull(st_numgeometries({geometry}), 1))";
    /// The number of rings, with the holes.
    num_rings(geometry) = "st_nrings({geometry})";
    /// The number of holes in a polygon.
    num_interior_rings(polygon) = "st_numinteriorrings({polygon})" on [mysql, mariadb];
    /// The number of faces of a polyhedral surface.
    num_patches(surface) = "st_numpatches({surface})";
    /// The number of parts of a compound curve. Needs PostGIS 3.5.
    num_curves(curve) = "st_numcurves({curve})";

    /// Part `number`, counted from 1.
    geometry_n(geometry, number) = "st_geometryn({geometry}, {number}::int4)",
        mysql = "ifnull(st_geometryn({geometry}, {number}), if({number} = 1 and st_numgeometries({geometry}) is null, {geometry}, null))",
        mariadb = "ifnull(st_geometryn({geometry}, {number}), if({number} = 1 and st_numgeometries({geometry}) is null, {geometry}, null))";
    /// Position `number` of a line, counted from 1, or from the end when it's negative.
    point_n(line, number) = "st_pointn({line}, {number}::int4)",
        mysql = "st_pointn({line}, if({number} < 0, st_numpoints({line}) + {number} + 1, {number}))",
        mariadb = "st_pointn({line}, if({number} < 0, st_numpoints({line}) + {number} + 1, {number}))";
    /// Hole `number` of a polygon as a line, counted from 1.
    interior_ring_n(polygon, number) = "st_interiorringn({polygon}, {number}::int4)",
        mysql = "st_interiorringn({polygon}, {number})",
        mariadb = "st_interiorringn({polygon}, {number})";
    /// Face `number` of a polyhedral surface, counted from 1.
    patch_n(surface, number) = "st_patchn({surface}, {number}::int4)";
    /// Part `number` of a compound curve, counted from 1. Needs PostGIS 3.5.
    curve_n(curve, number) = "st_curven({curve}, {number}::int4)";
    /// The outer ring of a polygon as a line.
    exterior_ring(polygon) = "st_exteriorring({polygon})" on [mysql, mariadb];
    /// The first position of a line.
    start_point(line) = "st_startpoint({line})" on [mysql, mariadb];
    /// The last position of a line.
    end_point(line) = "st_endpoint({line})" on [mysql, mariadb];
    /// Every position as a multi-point.
    points(geometry) = "st_points({geometry})";

    /// One row for each simple part. Use it in a select list.
    dump(geometry) = "(st_dump({geometry})).geom";
    /// One row for each position. Use it in a select list.
    dump_points(geometry) = "(st_dumppoints({geometry})).geom";
    /// One row for each ring of a polygon. Use it in a select list.
    dump_rings(polygon) = "(st_dumprings({polygon})).geom";
    /// One row for each segment. Use it in a select list.
    dump_segments(geometry) = "(st_dumpsegments({geometry})).geom";

    /// The bounding box as a polygon.
    envelope(geometry) = "st_envelope({geometry})" on [mysql, mariadb];
    /// The diagonal of the bounding box as a line.
    bounding_diagonal(geometry) = "st_boundingdiagonal({geometry})";
    /// The edge: the ends of a line, or the rings of an area.
    boundary(geometry) = "st_boundary({geometry})";
}
