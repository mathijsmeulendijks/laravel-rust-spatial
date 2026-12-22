//! Conditions on one or two geometries.

use super::*;

functions! {
    /// Whether the geometries share any position. Uses a spatial index.
    intersects(left, right) -> Condition = "st_intersects({left}, {right})" on [mysql], mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and st_intersects({left}, {right}))";
    /// Whether the geometries share no position. It can't use a spatial index, so prefer
    /// `!intersects(..)` with a condition that can.
    disjoint(left, right) -> Condition = "st_disjoint({left}, {right})", mysql = "case when {left} is null or {right} is null then null when st_srid({left}) = st_srid({right}) then ifnull(st_disjoint(st_srid({left}, 0), st_srid({right}, 0)), true) else st_disjoint({left}, {right}) end", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and case when {left} is null or {right} is null then null else ifnull(st_disjoint({left}, {right}), true) end)";
    /// Whether `inner` lies in `outer`, and not only on its edge. Uses a spatial index.
    contains(outer, inner) -> Condition = "st_contains({outer}, {inner})", mysql = "(mbrintersects({outer}, {inner}) and st_contains(st_srid({outer}, 0), st_srid({inner}, 0)))", mariadb = "(if(st_srid({outer}) <> st_srid({inner}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({outer})), true) and (st_intersects({outer}, {inner}) and case when st_dimension({outer}) < 2 and st_dimension({inner}) < 2 and (greatest(st_isclosed({outer}), st_isclosed({inner})) = 1 or 'MULTILINESTRING' in (st_geometrytype({outer}), st_geometrytype({inner}))) then exp(1000 + length('MariaDB takes the end of a closed line for its boundary') + st_dimension({outer})) else st_contains({outer}, {inner}) and not st_touches({outer}, {inner}) end))";
    /// Whether `inner` lies inside `outer` without touching its edge. Uses a spatial index.
    contains_properly(outer, inner) -> Condition = "st_containsproperly({outer}, {inner})";
    /// Whether `inner` lies in `outer`, and not only on its edge. Uses a spatial index.
    within(inner, outer) -> Condition = "st_within({inner}, {outer})", mysql = "(mbrintersects({inner}, {outer}) and st_within(st_srid({inner}, 0), st_srid({outer}, 0)))", mariadb = "(if(st_srid({inner}) <> st_srid({outer}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({inner})), true) and (st_intersects({inner}, {outer}) and case when st_dimension({inner}) < 2 and st_dimension({outer}) < 2 and (greatest(st_isclosed({inner}), st_isclosed({outer})) = 1 or 'MULTILINESTRING' in (st_geometrytype({inner}), st_geometrytype({outer}))) then exp(1000 + length('MariaDB takes the end of a closed line for its boundary') + st_dimension({inner})) else st_within({inner}, {outer}) and not st_touches({inner}, {outer}) end))";
    /// Whether no position of `inner` lies outside `outer`. Unlike [`contains`], positions on the
    /// edge count, and it works on geographies. Uses a spatial index.
    covers(outer, inner) -> Condition = "st_covers({outer}, {inner})";
    /// Whether no position of `inner` lies outside `outer`. Uses a spatial index.
    covered_by(inner, outer) -> Condition = "st_coveredby({inner}, {outer})";
    /// Whether the geometries share some but not all interior positions, such as a road that
    /// crosses a river. Uses a spatial index.
    crosses(left, right) -> Condition = "st_crosses({left}, {right})", mysql = "(mbrintersects({left}, {right}) and (ifnull(st_crosses(st_srid({left}, 0), st_srid({right}, 0)), false) or ifnull(st_crosses(st_srid({right}, 0), st_srid({left}, 0)), st_dimension({left}) + st_dimension({right}) < 0)))", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and (st_intersects({left}, {right}) and case when st_dimension({left}) < 2 and st_dimension({right}) < 2 and (greatest(st_isclosed({left}), st_isclosed({right})) = 1 or 'MULTILINESTRING' in (st_geometrytype({left}), st_geometrytype({right}))) then exp(1000 + length('MariaDB takes the end of a closed line for its boundary') + st_dimension({left})) else case sign(st_dimension({left}) - st_dimension({right})) when -1 then st_relate({left}, {right}, 'T*T******') when 1 then st_relate({left}, {right}, 'T*****T**') else st_dimension({left}) = 1 and st_relate({left}, {right}, 'T********') and st_dimension(st_intersection({left}, {right})) = 0 end end))";
    /// Whether geometries of the same dimension overlap without one containing the other. Uses a
    /// spatial index.
    overlaps(left, right) -> Condition = "st_overlaps({left}, {right})", mysql = "(mbrintersects({left}, {right}) and ifnull(st_overlaps(st_srid({left}, 0), st_srid({right}, 0)), st_dimension({left}) + st_dimension({right}) < 0))", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and (mbrintersects({left}, {right}) and st_dimension({left}) = st_dimension({right}) and st_relate({left}, {right}, 'T*T***T**') and (st_dimension({left}) <> 1 or st_dimension(st_intersection({left}, {right})) = 1)))";
    /// Whether the geometries share an edge or a corner, but no interior. Uses a spatial index.
    touches(left, right) -> Condition = "st_touches({left}, {right})", mysql = "(mbrintersects({left}, {right}) and ifnull(st_touches(st_srid({left}, 0), st_srid({right}, 0)), st_dimension({left}) + st_dimension({right}) < 0))", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and (st_intersects({left}, {right}) and case when st_dimension({left}) < 2 and st_dimension({right}) < 2 and (greatest(st_isclosed({left}), st_isclosed({right})) = 1 or 'MULTILINESTRING' in (st_geometrytype({left}), st_geometrytype({right}))) then exp(1000 + length('MariaDB takes the end of a closed line for its boundary') + st_dimension({left})) else st_touches({left}, {right}) end))";
    /// Whether the geometries cover the same positions, in any order. Uses a spatial index.
    equals(left, right) -> Condition = "st_equals({left}, {right})", mysql = "(mbrintersects({left}, {right}) and st_equals(st_srid({left}, 0), st_srid({right}, 0)))", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and st_equals({left}, {right}))";
    /// Whether the geometries have the same positions in the same order.
    ordering_equals(left, right) -> Condition = "st_orderingequals({left}, {right})";
    /// Whether the relation between the geometries matches a DE-9IM `pattern`, such as
    /// `T*T***T**`.
    relate(left, right, pattern) -> Condition = "st_relate({left}, {right}, {pattern}::text)", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and (case when {pattern} regexp '[012]' or 1 in (st_isclosed({left}), st_isclosed({right})) or 'MULTILINESTRING' in (st_geometrytype({left}), st_geometrytype({right})) then exp(1000 + length('MariaDB only relates open lines, and has no dimensions in patterns') + st_dimension({left})) else st_relate({left}, {right}, {pattern}) end) = 1)";
    /// Whether a DE-9IM `matrix`, as [`relate_matrix`] returns, matches a `pattern`.
    relate_match(matrix, pattern) -> Condition = "st_relatematch({matrix}::text, {pattern}::text)";

    /// Whether the geometries are at most `distance` apart: in meters for geographies, and in the
    /// units of the coordinate system for geometries. Uses a spatial index.
    dwithin(left, right, distance) -> Condition = "st_dwithin({left}, {right}, {distance}::float8)", mysql = "st_distance({left}, {right}) <= {distance}", mariadb = "case when st_srid({left}) <> st_srid({right}) then exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})) when st_srid({left}) between 4000 and 4999 then exp(1000 + length('MariaDB would answer in degrees, see st::distance_on_sphere') + st_srid({left})) when st_dimension({left}) + st_dimension({right}) > 0 then exp(1000 + length('MariaDB only measures the distance between points') + st_dimension({left})) else st_distance({left}, {right}) end <= {distance}";
    /// Whether geometries in degrees are at most `distance` meters apart on a sphere. MySQL and MariaDB
    /// only take points. On PostgreSQL, a geography uses a spatial index.
    dwithin_on_sphere(left, right, distance) -> Condition =
        "st_dwithin({left}::geography, {right}::geography, {distance}::float8, false)", mysql = "st_distance_sphere({left}, {right}, 6371008.7714150598) <= {distance}", mariadb = "case when st_srid({left}) <> st_srid({right}) then exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})) when st_srid({left}) <> 0 and st_srid({left}) not between 4000 and 4999 then exp(1000 + length('MariaDB needs longitudes and latitudes on a sphere') + st_srid({left})) else st_distance_sphere({left}, {right}, 6371008.7714150598) end <= {distance}";
    /// Whether every position of each geometry is at most `distance` from the other. Uses a spatial
    /// index.
    dfully_within(left, right, distance) -> Condition = "st_dfullywithin({left}, {right}, {distance}::float8)";
    /// Whether a point is inside the circle around `x` and `y`.
    point_inside_circle(point, x, y, radius) -> Condition =
        "st_pointinsidecircle({point}, {x}::float8, {y}::float8, {radius}::float8)";
    /// [`intersects`] with Z coordinates.
    intersects_3d(left, right) -> Condition = "st_3dintersects({left}, {right})";
    /// [`dwithin`] with Z coordinates.
    dwithin_3d(left, right, distance) -> Condition = "st_3ddwithin({left}, {right}, {distance}::float8)";
    /// [`dfully_within`] with Z coordinates.
    dfully_within_3d(left, right, distance) -> Condition = "st_3ddfullywithin({left}, {right}, {distance}::float8)";

    /// Whether the bounding boxes intersect (`&&`). Uses a spatial index.
    bbox_overlaps(left, right) -> Condition = "{left} && {right}", mysql = "(mbrintersects({left}, {right}) and mbrintersects(st_srid({left}, 0), st_srid({right}, 0)))", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and mbrintersects({left}, {right}))";
    /// Whether the bounding boxes intersect in every dimension (`&&&`). Uses an n-D index.
    bbox_overlaps_nd(left, right) -> Condition = "{left} &&& {right}";
    /// Whether the bounding box of `outer` contains that of `inner` (`~`). Uses a spatial index.
    bbox_contains(outer, inner) -> Condition = "{outer} ~ {inner}", mysql = "(mbrintersects({outer}, {inner}) and mbrcovers(st_srid({outer}, 0), st_srid({inner}, 0)))", mariadb = "(if(st_srid({outer}) <> st_srid({inner}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({outer})), true) and mbrcontains({outer}, {inner}))";
    /// Whether the bounding box of `outer` contains that of `inner` (`@`). Uses a spatial index.
    bbox_within(inner, outer) -> Condition = "{inner} @ {outer}", mysql = "(mbrintersects({inner}, {outer}) and mbrcoveredby(st_srid({inner}, 0), st_srid({outer}, 0)))", mariadb = "(if(st_srid({inner}) <> st_srid({outer}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({inner})), true) and mbrcontains({outer}, {inner}))";
    /// Whether the bounding boxes are the same (`~=`). Uses a spatial index.
    bbox_equals(left, right) -> Condition = "{left} ~= {right}", mysql = "(mbrintersects({left}, {right}) and mbrequals(st_srid({left}, 0), st_srid({right}, 0)))", mariadb = "(if(st_srid({left}) <> st_srid({right}), exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})), true) and mbrequal({left}, {right}))";
    /// Whether the bounding box of `left` is strictly to the left (`<<`). Uses a spatial index.
    left_of(left, right) -> Condition = "{left} << {right}";
    /// Whether the bounding box of `left` is strictly to the right (`>>`). Uses a spatial index.
    right_of(left, right) -> Condition = "{left} >> {right}";
    /// Whether the bounding box of `left` doesn't extend to the right of the other (`&<`). Uses a
    /// spatial index.
    overlaps_or_left_of(left, right) -> Condition = "{left} &< {right}";
    /// Whether the bounding box of `left` doesn't extend to the left of the other (`&>`). Uses a
    /// spatial index.
    overlaps_or_right_of(left, right) -> Condition = "{left} &> {right}";
    /// Whether the bounding box of `left` is strictly above (`|>>`). Uses a spatial index.
    above(left, right) -> Condition = "{left} |>> {right}";
    /// Whether the bounding box of `left` is strictly below (`<<|`). Uses a spatial index.
    below(left, right) -> Condition = "{left} <<| {right}";
    /// Whether the bounding box of `left` doesn't extend below the other (`|&>`). Uses a spatial
    /// index.
    overlaps_or_above(left, right) -> Condition = "{left} |&> {right}";
    /// Whether the bounding box of `left` doesn't extend above the other (`&<|`). Uses a spatial
    /// index.
    overlaps_or_below(left, right) -> Condition = "{left} &<| {right}";

    /// Whether the geometry follows the rules for its kind, such as that a polygon doesn't cross
    /// itself.
    is_valid(geometry) -> Condition = "st_isvalid({geometry})", mysql = "st_isvalid(st_srid({geometry}, 0))";
    /// Whether a line's measures increase, as in a track of moments.
    is_valid_trajectory(line) -> Condition = "st_isvalidtrajectory({line})";
    /// Whether the geometry has no positions.
    is_empty(geometry) -> Condition = "st_isempty({geometry})" on [mysql], mariadb = "if({geometry} is null, null, ifnull(st_numgeometries({geometry}), 1) = 0)";
    /// Whether the geometry doesn't cross or touch itself.
    is_simple(geometry) -> Condition = "st_issimple({geometry})", mysql = "st_issimple(st_srid({geometry}, 0))";
    /// Whether a line ends where it starts, or a surface encloses a volume.
    is_closed(geometry) -> Condition = "st_isclosed({geometry})", mysql = "(case when {geometry} is null then null when st_geometrytype({geometry}) like '%LINESTRING' then st_isclosed({geometry}) when st_geometrytype({geometry}) like 'GEOM%' then exp(1000 + length('MySQL can not tell whether a collection is closed') + st_srid({geometry})) else 1 end = 1)", mariadb = "(case when {geometry} is null then null when st_geometrytype({geometry}) like '%LINESTRING' then st_isclosed({geometry}) when st_geometrytype({geometry}) like 'GEOM%' then exp(1000 + length('MariaDB can not tell whether a collection is closed') + st_srid({geometry})) else 1 end = 1)";
    /// Whether a line is closed and doesn't cross itself.
    is_ring(line) -> Condition = "st_isring({line})", mysql = "(st_isclosed({line}) and st_issimple(st_srid({line}, 0)))";
    /// Whether the geometry has parts, as the multi kinds and collections do.
    is_collection(geometry) -> Condition = "st_iscollection({geometry})";
    /// Whether outer rings run counterclockwise and holes clockwise.
    is_polygon_ccw(geometry) -> Condition = "st_ispolygonccw({geometry})";
    /// Whether outer rings run clockwise and holes counterclockwise.
    is_polygon_cw(geometry) -> Condition = "st_ispolygoncw({geometry})";
    /// Whether the geometry has a circular arc.
    has_arc(geometry) -> Condition = "st_hasarc({geometry})";
    /// Whether positions have a Z coordinate. Needs PostGIS 3.5.
    has_z(geometry) -> Condition = "st_hasz({geometry})";
    /// Whether positions have a measure. Needs PostGIS 3.5.
    has_m(geometry) -> Condition = "st_hasm({geometry})";
    /// Whether two tracks, whose measures are moments, were ever at most `distance` apart.
    cpa_within(left, right, distance) -> Condition = "st_cpawithin({left}, {right}, {distance}::float8)";
}
