//! Conditions on one or two geometries.

use super::*;

functions! {
    /// Whether the geometries share any position. Uses a spatial index.
    intersects(left, right) -> Condition = "st_intersects({left}, {right})";
    /// Whether the geometries share no position. It can't use a spatial index, so prefer
    /// `!intersects(..)` with a condition that can.
    disjoint(left, right) -> Condition = "st_disjoint({left}, {right})";
    /// Whether `inner` lies in `outer`, and not only on its edge. Uses a spatial index.
    contains(outer, inner) -> Condition = "st_contains({outer}, {inner})";
    /// Whether `inner` lies inside `outer` without touching its edge. Uses a spatial index.
    contains_properly(outer, inner) -> Condition = "st_containsproperly({outer}, {inner})";
    /// Whether `inner` lies in `outer`, and not only on its edge. Uses a spatial index.
    within(inner, outer) -> Condition = "st_within({inner}, {outer})";
    /// Whether no position of `inner` lies outside `outer`. Unlike [`contains`], positions on the
    /// edge count, and it works on geographies. Uses a spatial index.
    covers(outer, inner) -> Condition = "st_covers({outer}, {inner})";
    /// Whether no position of `inner` lies outside `outer`. Uses a spatial index.
    covered_by(inner, outer) -> Condition = "st_coveredby({inner}, {outer})";
    /// Whether the geometries share some but not all interior positions, such as a road that
    /// crosses a river. Uses a spatial index.
    crosses(left, right) -> Condition = "st_crosses({left}, {right})";
    /// Whether geometries of the same dimension overlap without one containing the other. Uses a
    /// spatial index.
    overlaps(left, right) -> Condition = "st_overlaps({left}, {right})";
    /// Whether the geometries share an edge or a corner, but no interior. Uses a spatial index.
    touches(left, right) -> Condition = "st_touches({left}, {right})";
    /// Whether the geometries cover the same positions, in any order. Uses a spatial index.
    equals(left, right) -> Condition = "st_equals({left}, {right})";
    /// Whether the geometries have the same positions in the same order.
    ordering_equals(left, right) -> Condition = "st_orderingequals({left}, {right})";
    /// Whether the relation between the geometries matches a DE-9IM `pattern`, such as
    /// `T*T***T**`.
    relate(left, right, pattern) -> Condition = "st_relate({left}, {right}, {pattern}::text)";
    /// Whether a DE-9IM `matrix`, as [`relate_matrix`] returns, matches a `pattern`.
    relate_match(matrix, pattern) -> Condition = "st_relatematch({matrix}::text, {pattern}::text)";

    /// Whether the geometries are at most `distance` apart: in meters for geographies, and in the
    /// units of the coordinate system for geometries. Uses a spatial index.
    dwithin(left, right, distance) -> Condition = "st_dwithin({left}, {right}, {distance}::float8)";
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
    bbox_overlaps(left, right) -> Condition = "{left} && {right}";
    /// Whether the bounding boxes intersect in every dimension (`&&&`). Uses an n-D index.
    bbox_overlaps_nd(left, right) -> Condition = "{left} &&& {right}";
    /// Whether the bounding box of `outer` contains that of `inner` (`~`). Uses a spatial index.
    bbox_contains(outer, inner) -> Condition = "{outer} ~ {inner}";
    /// Whether the bounding box of `outer` contains that of `inner` (`@`). Uses a spatial index.
    bbox_within(inner, outer) -> Condition = "{inner} @ {outer}";
    /// Whether the bounding boxes are the same (`~=`). Uses a spatial index.
    bbox_equals(left, right) -> Condition = "{left} ~= {right}";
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
    is_valid(geometry) -> Condition = "st_isvalid({geometry})";
    /// Whether a line's measures increase, as in a track of moments.
    is_valid_trajectory(line) -> Condition = "st_isvalidtrajectory({line})";
    /// Whether the geometry has no positions.
    is_empty(geometry) -> Condition = "st_isempty({geometry})";
    /// Whether the geometry doesn't cross or touch itself.
    is_simple(geometry) -> Condition = "st_issimple({geometry})";
    /// Whether a line ends where it starts, or a surface encloses a volume.
    is_closed(geometry) -> Condition = "st_isclosed({geometry})";
    /// Whether a line is closed and doesn't cross itself.
    is_ring(line) -> Condition = "st_isring({line})";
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
