//! Distances, lengths, areas, and angles.

use super::*;

functions! {
    /// The shortest distance: in meters for geographies, and in the units of the coordinate system
    /// for geometries. To find the nearest rows, order by [`knn`], which uses an index.
    distance(left, right) = "st_distance({left}, {right})" on [mysql], mariadb = "case when st_srid({left}) <> st_srid({right}) then exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})) when st_srid({left}) between 4000 and 4999 then exp(1000 + length('MariaDB would answer in degrees, see st::distance_on_sphere') + st_srid({left})) when st_dimension({left}) + st_dimension({right}) > 0 then exp(1000 + length('MariaDB only measures the distance between points') + st_dimension({left})) else st_distance({left}, {right}) end";
    /// The shortest distance between geographies on a sphere, which is faster and less exact.
    distance_on_sphere(left, right) = "st_distance({left}::geography, {right}::geography, false)", mysql = "st_distance_sphere({left}, {right}, 6371008.7714150598)", mariadb = "case when st_srid({left}) <> st_srid({right}) then exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})) when st_srid({left}) <> 0 and st_srid({left}) not between 4000 and 4999 then exp(1000 + length('MariaDB needs longitudes and latitudes on a sphere') + st_srid({left})) else st_distance_sphere({left}, {right}, 6371008.7714150598) end";
    /// The distance to order by (`<->`), so that a spatial index finds the nearest rows.
    knn(left, right) = "({left} <-> {right})", mysql = "st_distance({left}, {right})", mariadb = "case when st_srid({left}) <> st_srid({right}) then exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})) when st_srid({left}) between 4000 and 4999 then exp(1000 + length('MariaDB would answer in degrees, see st::distance_on_sphere') + st_srid({left})) when st_dimension({left}) + st_dimension({right}) > 0 then exp(1000 + length('MariaDB only measures the distance between points') + st_dimension({left})) else st_distance({left}, {right}) end";
    /// The distance between bounding boxes (`<#>`), for ordering with a spatial index.
    bbox_distance(left, right) = "({left} <#> {right})";
    /// The n-D distance to order by (`<<->>`), for an n-D index.
    knn_nd(left, right) = "({left} <<->> {right})";
    /// The distance between tracks at their closest point of approach (`|=|`), for ordering with
    /// an n-D index.
    knn_cpa(left, right) = "({left} |=| {right})";
    /// The distance in meters between geometries in degrees, on a sphere.
    distance_sphere(left, right) = "st_distancesphere({left}, {right})", mysql = "st_distance_sphere({left}, {right}, 6371008.7714150598)", mariadb = "case when st_srid({left}) <> st_srid({right}) then exp(1000 + length('MariaDB got two coordinate systems') + st_srid({left})) when st_srid({left}) <> 0 and st_srid({left}) not between 4000 and 4999 then exp(1000 + length('MariaDB needs longitudes and latitudes on a sphere') + st_srid({left})) else st_distance_sphere({left}, {right}, 6371008.7714150598) end";
    /// The distance in meters between geometries in degrees, on the WGS 84 spheroid.
    distance_spheroid(left, right) = "st_distancespheroid({left}, {right})";
    /// The shortest distance with Z coordinates.
    distance_3d(left, right) = "st_3ddistance({left}, {right})";
    /// The longest distance between positions of the geometries.
    max_distance(left, right) = "st_maxdistance({left}, {right})";
    /// The longest distance with Z coordinates.
    max_distance_3d(left, right) = "st_3dmaxdistance({left}, {right})";
    /// How far the geometries are from being similar, by their furthest mismatch.
    hausdorff_distance(left, right) = "st_hausdorffdistance({left}, {right})" on [mysql];
    /// [`hausdorff_distance`] with each segment split into parts of at most the fraction
    /// `densify`.
    hausdorff_distance_densified(left, right, densify) =
        "st_hausdorffdistance({left}, {right}, {densify}::float8)";
    /// How far two lines are from being similar, along their direction. A `densify` of -1 compares
    /// only their positions.
    frechet_distance(left, right, densify) = "st_frechetdistance({left}, {right}, {densify}::float8)";
    /// The shortest distance between two tracks at the same moment.
    distance_cpa(left, right) = "st_distancecpa({left}, {right})";
    /// The measure, or moment, when two tracks were closest.
    closest_point_of_approach(left, right) = "st_closestpointofapproach({left}, {right})";

    /// The area: in square meters for geographies, and in square units of the coordinate system for
    /// geometries.
    area(geometry) = "st_area({geometry})" on [mysql],
        mariadb = "if(st_srid({geometry}) between 4000 and 4999, exp(1000 + length('MariaDB would answer in degrees, see st::distance_on_sphere') + st_srid({geometry})), st_area({geometry}))";
    /// The length of lines: in meters for geographies, and in the units of the coordinate system for
    /// geometries.
    length(geometry) = "st_length({geometry})" on [mysql],
        mariadb = "if(st_srid({geometry}) between 4000 and 4999, exp(1000 + length('MariaDB would answer in degrees, see st::distance_on_sphere') + st_srid({geometry})), st_length({geometry}))";
    /// The length of lines with Z coordinates.
    length_3d(geometry) = "st_3dlength({geometry})";
    /// The length in meters of lines in degrees, on a `spheroid` such as
    /// `SPHEROID["WGS 84",6378137,298.257223563]`.
    length_spheroid(geometry, spheroid) = "st_lengthspheroid({geometry}, {spheroid}::text::spheroid)";
    /// The length of the edges of areas.
    perimeter(geometry) = "st_perimeter({geometry})";
    /// The length of the edges of areas with Z coordinates.
    perimeter_3d(geometry) = "st_3dperimeter({geometry})";

    /// The direction from one point to another, in radians clockwise from north.
    azimuth(origin, target) = "st_azimuth({origin}, {target})";
    /// The angle in radians between two lines, clockwise.
    angle(left, right) = "st_angle({left}, {right})";
    /// The angle in radians at `corner` between the points `from` and `to`, clockwise.
    angle_at(from, corner, to) = "st_angle({from}, {corner}, {to})";
    /// How far a position can move before the geometry becomes invalid.
    minimum_clearance(geometry) = "st_minimumclearance({geometry})";
    /// The radius of the smallest circle around the geometry.
    minimum_bounding_radius(geometry) = "(st_minimumboundingradius({geometry})).radius";
    /// The radius of the largest circle inside the geometry.
    maximum_inscribed_circle_radius(geometry) = "(st_maximuminscribedcircle({geometry})).radius";
    /// The radius of the largest circle that has none of the geometry in it.
    largest_empty_circle_radius(geometry) = "(st_largestemptycircle({geometry})).radius";

    /// The DE-9IM matrix that describes how the geometries relate, as text.
    relate_matrix(left, right) = "st_relate({left}, {right})";
    /// [`relate_matrix`] with a rule for the ends of lines, from 1 to 4.
    relate_matrix_with_rule(left, right, rule) = "st_relate({left}, {right}, {rule}::int4)";
    /// How the line `left` crosses `right`: 0 for not, -1 to the left, 1 to the right, and up to 3
    /// for several times.
    line_crossing_direction(left, right) = "st_linecrossingdirection({left}, {right})";
}
