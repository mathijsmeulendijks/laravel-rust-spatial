//! Coordinate systems, and moving, turning, and scaling.

use super::*;

functions! {
    /// The geometry converted to another coordinate system.
    transform(geometry, srid) = "st_transform({geometry}, {srid}::int4)",
        mysql = "st_transform({geometry}, {srid})";
    /// The geometry converted to a coordinate system in PROJ text, such as `+proj=robin`.
    transform_to(geometry, projection) = "st_transform({geometry}, {projection}::text)";
    /// The geometry converted between coordinate systems in PROJ text.
    transform_between(geometry, from, to) = "st_transform({geometry}, {from}::text, {to}::text)";
    /// The geometry converted by a PROJ pipeline.
    transform_pipeline(geometry, pipeline, srid) =
        "st_transformpipeline({geometry}, {pipeline}::text, {srid}::int4)";
    /// The geometry converted by a PROJ pipeline in reverse.
    inverse_transform_pipeline(geometry, pipeline, srid) =
        "st_inversetransformpipeline({geometry}, {pipeline}::text, {srid}::int4)";
    /// The geometry with another SRID and the same coordinates.
    set_srid(geometry, srid) = "st_setsrid({geometry}, {srid}::int4)",
        mysql = "st_srid({geometry}, {srid})",
        mariadb = "st_geomfromwkb(st_asbinary({geometry}), {srid})";

    /// The geometry moved.
    translate(geometry, dx, dy) = "st_translate({geometry}, {dx}::float8, {dy}::float8)";
    /// The geometry moved, with Z coordinates.
    translate_3d(geometry, dx, dy, dz) =
        "st_translate({geometry}, {dx}::float8, {dy}::float8, {dz}::float8)";
    /// The geometry with its coordinates multiplied.
    scale(geometry, x, y) = "st_scale({geometry}, {x}::float8, {y}::float8)";
    /// The geometry with its coordinates multiplied, with Z coordinates.
    scale_3d(geometry, x, y, z) = "st_scale({geometry}, {x}::float8, {y}::float8, {z}::float8)";
    /// The geometry scaled around `origin` by the coordinates of the point `factors`.
    scale_around(geometry, factors, origin) = "st_scale({geometry}, {factors}, {origin})";
    /// The geometry moved and then multiplied.
    trans_scale(geometry, dx, dy, x, y) =
        "st_transscale({geometry}, {dx}::float8, {dy}::float8, {x}::float8, {y}::float8)";
    /// The geometry turned counterclockwise around 0, 0 by `radians`.
    rotate(geometry, radians) = "st_rotate({geometry}, {radians}::float8)";
    /// The geometry turned counterclockwise around `origin` by `radians`.
    rotate_around(geometry, radians, origin) = "st_rotate({geometry}, {radians}::float8, {origin})";
    /// The geometry turned around the X axis by `radians`.
    rotate_x(geometry, radians) = "st_rotatex({geometry}, {radians}::float8)";
    /// The geometry turned around the Y axis by `radians`.
    rotate_y(geometry, radians) = "st_rotatey({geometry}, {radians}::float8)";
    /// The geometry turned around the Z axis by `radians`.
    rotate_z(geometry, radians) = "st_rotatez({geometry}, {radians}::float8)";
    /// The geometry with X as `ax + by + dx` and Y as `cx + dy + dy`.
    affine(geometry, a, b, c, d, dx, dy) =
        "st_affine({geometry}, {a}::float8, {b}::float8, {c}::float8, {d}::float8, {dx}::float8, {dy}::float8)";
    /// The point at `distance` from `origin` in the direction `azimuth`, in radians clockwise from
    /// north. The distance is in meters for geographies.
    project(origin, distance, azimuth) = "st_project({origin}, {distance}::float8, {azimuth}::float8)";
    /// The point at `distance` beyond `to`, on the line from `from`.
    project_beyond(from, to, distance) = "st_project({from}, {to}, {distance}::float8)";
    /// The geometry with longitudes from -180 to 0 as 180 to 360, or the other way around.
    shift_longitude(geometry) = "st_shiftlongitude({geometry})";
    /// The geometry split at the X coordinate `wrap`, with the parts on one side moved by `shift`.
    wrap_x(geometry, wrap, shift) = "st_wrapx({geometry}, {wrap}::float8, {shift}::float8)";
    /// The geometry with X and Y swapped, such as for data with the latitude first.
    flip_coordinates(geometry) = "st_flipcoordinates({geometry})";
    /// The geometry with two coordinates swapped, such as `xz`.
    swap_ordinates(geometry, ordinates) = "st_swapordinates({geometry}, {ordinates}::text::cstring)";

    /// The geometry with only X and Y.
    force_2d(geometry) = "st_force2d({geometry})";
    /// The geometry with a Z coordinate, which is `z` where it had none.
    force_3d(geometry, z) = "st_force3dz({geometry}, {z}::float8)";
    /// The geometry with a measure, which is `m` where it had none.
    force_3dm(geometry, m) = "st_force3dm({geometry}, {m}::float8)";
    /// The geometry with a Z coordinate and a measure.
    force_4d(geometry, z, m) = "st_force4d({geometry}, {z}::float8, {m}::float8)";
    /// The geometry as a collection.
    force_collection(geometry) = "st_forcecollection({geometry})";
    /// The geometry as its curved kind, such as a polygon as a curve polygon.
    force_curve(geometry) = "st_forcecurve({geometry})";
    /// The geometry with only the kinds of the Simple Features 1.1 standard.
    force_sfs(geometry) = "st_forcesfs({geometry})";
    /// The geometry with outer rings counterclockwise and holes clockwise, as GeoJSON wants.
    force_polygon_ccw(geometry) = "st_forcepolygonccw({geometry})";
    /// The geometry with outer rings clockwise and holes counterclockwise.
    force_polygon_cw(geometry) = "st_forcepolygoncw({geometry})";
    /// The geometry with the area on the right of its rings, which is clockwise.
    force_rhr(geometry) = "st_forcerhr({geometry})";
    /// The geometry as its multi kind.
    multi(geometry) = "st_multi({geometry})";
}
