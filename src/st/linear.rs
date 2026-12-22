//! Positions along lines, and changes to a line's positions.

use super::*;

functions! {
    /// The point at a `fraction` of the line, from 0 to 1.
    line_interpolate_point(line, fraction) = "st_lineinterpolatepoint({line}, {fraction}::float8)",
        mysql = "st_lineinterpolatepoint({line}, {fraction})";
    /// Points at every `fraction` of the line.
    line_interpolate_points(line, fraction) = "st_lineinterpolatepoints({line}, {fraction}::float8, true)", mysql = "if(st_numgeometries(st_lineinterpolatepoints({line}, {fraction})) = 1, st_geometryn(st_lineinterpolatepoints({line}, {fraction}), 1), st_lineinterpolatepoints({line}, {fraction}))";
    /// The point at a `fraction` of the line, with Z coordinates.
    line_interpolate_point_3d(line, fraction) = "st_3dlineinterpolatepoint({line}, {fraction}::float8)";
    /// How far along the line the closest position to `point` is, from 0 to 1.
    line_locate_point(line, point) = "st_linelocatepoint({line}, {point})";
    /// The part of the line between two fractions.
    line_substring(line, from, to) = "st_linesubstring({line}, {from}::float8, {to}::float8)";
    /// The line made longer at its end and at its start. Needs PostGIS 3.4.
    line_extend(line, forward, backward) =
        "st_lineextend({line}, {forward}::float8, {backward}::float8)";
    /// The positions at a `measure`.
    locate_along(line, measure) = "st_locatealong({line}, {measure}::float8)";
    /// The parts between two measures.
    locate_between(line, from, to) = "st_locatebetween({line}, {from}::float8, {to}::float8)";
    /// The parts between two elevations.
    locate_between_elevations(line, from, to) =
        "st_locatebetweenelevations({line}, {from}::float8, {to}::float8)";
    /// The measure of the line at its closest position to `point`.
    interpolate_point(line, point) = "st_interpolatepoint({line}, {point})";
    /// The line with measures that go from `start` to `end`.
    add_measure(line, start, end) = "st_addmeasure({line}, {start}::float8, {end}::float8)";

    /// The line with `point` added at its end.
    add_point(line, point) = "st_addpoint({line}, {point})";
    /// The line with `point` inserted before the position `index`, counted from 0.
    add_point_at(line, point, index) = "st_addpoint({line}, {point}, {index}::int4)";
    /// The line without the position `index`, counted from 0.
    remove_point(line, index) = "st_removepoint({line}, {index}::int4)";
    /// The line with the position `index`, counted from 0, replaced by `point`.
    set_point(line, index, point) = "st_setpoint({line}, {index}::int4, {point})";
    /// The closed line with `point`, which is on it, as its start.
    scroll(line, point) = "st_scroll({line}, {point})";
    /// The line in the other direction.
    reverse(geometry) = "st_reverse({geometry})";
    /// Lines that touch at their ends sewn together.
    line_merge(lines) = "st_linemerge({lines})";
    /// [`line_merge`] that only joins lines with the same direction. Needs PostGIS 3.3 with GEOS
    /// 3.11.
    line_merge_directed(lines) = "st_linemerge({lines}, true)";
    /// The line through the points of a multi-point.
    line_from_multi_point(points) = "st_linefrommultipoint({points})";
    /// Curves turned into straight lines.
    curve_to_line(geometry) = "st_curvetoline({geometry})";
    /// Lines that look like circles turned into curves.
    line_to_curve(geometry) = "st_linetocurve({geometry})";
}
