//! Geometries from numbers, text, and binary.

use super::*;

functions! {
    /// The value as a `geometry`, such as a geography that a function doesn't take.
    geometry(value) = "{value}::geometry",
        mysql = "{value}",
        mariadb = "{value}";
    /// The value as a `geography`, to measure in meters. Its coordinates must be in degrees.
    geography(value) = "{value}::geography", mysql = "if(st_srid({value}) = 0, st_srid({value}, 4326), {value})", mariadb = "if(st_srid({value}) = 0, st_geomfromwkb(st_asbinary({value}), 4326), {value})";

    /// A point with X and Y.
    point(x, y) = "st_point({x}::float8, {y}::float8)",
        mysql = "point({x}, {y})",
        mariadb = "point({x}, {y})";
    /// A point with X and Y in a coordinate system.
    point_with_srid(x, y, srid) = "st_point({x}::float8, {y}::float8, {srid}::int4)",
        mysql = "st_srid(point({x}, {y}), {srid})",
        mariadb = "st_geomfromwkb(st_asbinary(point({x}, {y})), {srid})";
    /// A point with X, Y, and Z in a coordinate system.
    point_z(x, y, z, srid) = "st_pointz({x}::float8, {y}::float8, {z}::float8, {srid}::int4)";
    /// A point with X, Y, and a measure in a coordinate system.
    point_m(x, y, m, srid) = "st_pointm({x}::float8, {y}::float8, {m}::float8, {srid}::int4)";
    /// A point with X, Y, Z, and a measure in a coordinate system.
    point_zm(x, y, z, m, srid) =
        "st_pointzm({x}::float8, {y}::float8, {z}::float8, {m}::float8, {srid}::int4)";
    /// The line between two geometries. [`make_line_agg`] connects the points of several rows.
    make_line(from, to) = "st_makeline({from}, {to})";
    /// A polygon inside a closed line.
    make_polygon(ring) = "st_makepolygon({ring})";
    /// A polygon inside a closed line in a coordinate system.
    polygon(ring, srid) = "st_polygon({ring}, {srid}::int4)";
    /// The rectangle between two corners.
    make_envelope(min_x, min_y, max_x, max_y, srid) =
        "st_makeenvelope({min_x}::float8, {min_y}::float8, {max_x}::float8, {max_y}::float8, {srid}::int4)",
        mysql = "st_srid(st_envelope(linestring(point({min_x}, {min_y}), point({max_x}, {max_y}))), {srid})",
        mariadb = "st_geomfromwkb(st_asbinary(st_envelope(linestring(point({min_x}, {min_y}), point({max_x}, {max_y})))), {srid})";
    /// The box between two points.
    make_box_2d(low, high) = "st_makebox2d({low}, {high})::geometry";
    /// The box between two points with Z coordinates.
    make_box_3d(low, high) = "st_3dmakebox({low}, {high})::geometry";
    /// The square of a map tile in SRID 3857.
    tile_envelope(zoom, x, y) = "st_tileenvelope({zoom}::int4, {x}::int4, {y}::int4)";
    /// [`tile_envelope`] made larger by the fraction `margin` on each side.
    tile_envelope_with_margin(zoom, x, y, margin) =
        "st_tileenvelope({zoom}::int4, {x}::int4, {y}::int4, margin => {margin}::float8)";
    /// One hexagon of a grid with sides of `size`.
    hexagon(size, column, row, origin) = "st_hexagon({size}::float8, {column}::int4, {row}::int4, {origin})";
    /// One square of a grid with sides of `size`.
    square(size, column, row, origin) = "st_square({size}::float8, {column}::int4, {row}::int4, {origin})";
    /// One row for each hexagon of the grid that covers `bounds`. Use it in a select list.
    hexagon_grid(size, bounds) = "(st_hexagongrid({size}::float8, {bounds})).geom";
    /// One row for each square of the grid that covers `bounds`. Use it in a select list.
    square_grid(size, bounds) = "(st_squaregrid({size}::float8, {bounds})).geom";
    /// The shapes of letters.
    letters(text) = "st_letters({text}::text)";

    /// The geometry in well-known text, with or without an SRID.
    geom_from_ewkt(text) = "st_geomfromewkt({text}::text)";
    /// The geometry in well-known text, in a coordinate system.
    geom_from_text(text, srid) = "st_geomfromtext({text}::text, {srid}::int4)",
        mysql = "st_geomfromtext({text}, {srid}, 'axis-order=long-lat')",
        mariadb = "st_geomfromtext({text}, {srid})";
    /// The geography in well-known text.
    geog_from_text(text) = "st_geogfromtext({text}::text)";
    /// The geometry in PostGIS's extended well-known binary.
    geom_from_ewkb(bytes) = "st_geomfromewkb({bytes}::bytea)";
    /// The geometry in well-known binary, in a coordinate system.
    geom_from_wkb(bytes, srid) = "st_geomfromwkb({bytes}::bytea, {srid}::int4)",
        mysql = "st_geomfromwkb({bytes}, {srid}, 'axis-order=long-lat')",
        mariadb = "st_geomfromwkb(cast({bytes} as binary), {srid})";
    /// The geography in well-known binary.
    geog_from_wkb(bytes) = "st_geogfromwkb({bytes}::bytea)";
    /// The geometry in tiny well-known binary.
    geom_from_twkb(bytes) = "st_geomfromtwkb({bytes}::bytea)";
    /// The geometry in GeoJSON text.
    geom_from_geojson(text) = "st_geomfromgeojson({text}::text)", mysql = "st_geomfromgeojson({text})", mariadb = "st_geomfromwkb(st_asbinary(st_geomfromgeojson({text})), ifnull(nullif(cast(substring_index(json_value({text}, '$.crs.properties.name'), ':', -1) as unsigned), 0), 4326))";
    /// The geometry in GML text.
    geom_from_gml(text) = "st_geomfromgml({text}::text)";
    /// The geometry in KML text.
    geom_from_kml(text) = "st_geomfromkml({text}::text)";
    /// The geometry in MARC21/XML text.
    geom_from_marc21(text) = "st_geomfrommarc21({text}::text)";
    /// The rectangle of a GeoHash.
    geom_from_geohash(hash) = "st_geomfromgeohash({hash}::text)";
    /// The middle of a GeoHash's rectangle.
    point_from_geohash(hash) = "st_pointfromgeohash({hash}::text)", mysql = "st_pointfromgeohash({hash}, 0)";
    /// The line in Google's encoded polyline format.
    line_from_encoded_polyline(text) = "st_linefromencodedpolyline({text}::text)";
    /// The polygon that a multi-line in well-known text encloses.
    bd_poly_from_text(text, srid) = "st_bdpolyfromtext({text}::text, {srid}::int4)";
    /// The multi-polygon that a multi-line in well-known text encloses.
    bd_mpoly_from_text(text, srid) = "st_bdmpolyfromtext({text}::text, {srid}::int4)";
}
