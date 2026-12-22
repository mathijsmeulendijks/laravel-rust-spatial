//! Geometries as text and binary in other formats.

use super::*;

functions! {
    /// Well-known text.
    as_text(geometry) = "st_astext({geometry})" on [mariadb],
        mysql = "st_astext({geometry}, 'axis-order=long-lat')";
    /// Well-known text with at most `digits` decimals.
    as_text_with_digits(geometry, digits) = "st_astext({geometry}, {digits}::int4)";
    /// Well-known text with the SRID.
    as_ewkt(geometry) = "st_asewkt({geometry})";
    /// Well-known binary.
    as_binary(geometry) = "st_asbinary({geometry})" on [mariadb],
        mysql = "st_asbinary({geometry}, 'axis-order=long-lat')";
    /// Well-known binary with the SRID.
    as_ewkb(geometry) = "st_asewkb({geometry})";
    /// Well-known binary with the SRID, as hexadecimal text.
    as_hex_ewkb(geometry) = "st_ashexewkb({geometry})";
    /// Tiny well-known binary, rounded to `digits` decimals.
    as_twkb(geometry, digits) = "st_astwkb({geometry}, {digits}::int4)";
    /// GeoJSON text of the geometry.
    as_geojson(geometry) = "st_asgeojson({geometry})",
        mysql = "cast(if(st_srid({geometry}) in (0, 4326), st_asgeojson({geometry}, 9), json_insert(st_asgeojson({geometry}, 9), '$.crs', json_object('type', 'name', 'properties', json_object('name', concat('EPSG:', st_srid({geometry})))))) as char)",
        mariadb = "cast(if(st_srid({geometry}) in (0, 4326), st_asgeojson({geometry}, 9), json_insert(st_asgeojson({geometry}, 9), '$.crs', json_object('type', 'name', 'properties', json_object('name', concat('EPSG:', st_srid({geometry})))))) as char)";
    /// GeoJSON text with at most `digits` decimals, which makes a response much smaller.
    as_geojson_with_digits(geometry, digits) = "st_asgeojson({geometry}, {digits}::int4)",
        mysql = "cast(if(st_srid({geometry}) in (0, 4326), st_asgeojson({geometry}, {digits}), json_insert(st_asgeojson({geometry}, {digits}), '$.crs', json_object('type', 'name', 'properties', json_object('name', concat('EPSG:', st_srid({geometry})))))) as char)",
        mariadb = "cast(if(st_srid({geometry}) in (0, 4326), st_asgeojson({geometry}, {digits}), json_insert(st_asgeojson({geometry}, {digits}), '$.crs', json_object('type', 'name', 'properties', json_object('name', concat('EPSG:', st_srid({geometry})))))) as char)";
    /// The text of a GeoJSON feature: `row` with the geometry column `geometry_name`, and its other
    /// columns as properties. Pass a row as `db::raw!("places")`, where `places` is the table.
    as_geojson_feature(row, geometry_name) = "st_asgeojson({row}, {geometry_name}::text)";
    /// GML 3 text.
    as_gml(geometry) = "st_asgml(3, {geometry})";
    /// KML text.
    as_kml(geometry) = "st_askml({geometry})";
    /// The path data of an SVG.
    as_svg(geometry) = "st_assvg({geometry})";
    /// X3D text.
    as_x3d(geometry) = "st_asx3d({geometry})";
    /// Degrees, minutes, and seconds in a `template` such as `D°M'S.SSS"C`.
    as_lat_lon_text(point, template) = "st_aslatlontext({point}, {template}::text)";
    /// MARC21/XML text.
    as_marc21(geometry) = "st_asmarc21({geometry})";
    /// Google's encoded polyline format.
    as_encoded_polyline(line) = "st_asencodedpolyline({line})";
    /// The GeoHash of the geometry.
    geohash(geometry) = "st_geohash({geometry})";
    /// The GeoHash of the geometry with `length` characters, to group nearby points.
    geohash_with_length(geometry, length) = "st_geohash({geometry}, {length}::int4)",
        mysql = "st_geohash({geometry}, {length})";

    /// The geometry in the coordinates of a map tile with the bounds `tile`, as [`as_mvt`] needs it.
    as_mvt_geom(geometry, tile) = "st_asmvtgeom({geometry}, {tile}::box2d)";
    /// [`as_mvt_geom`] with a tile of `extent` units wide, and geometries clipped at `buffer` units
    /// around it.
    as_mvt_geom_with(geometry, tile, extent, buffer) =
        "st_asmvtgeom({geometry}, {tile}::box2d, {extent}::int4, {buffer}::int4)";
    /// Aggregate rows into a layer of a Mapbox vector tile. Pass the rows as `db::raw!("tile")`,
    /// where `tile` is a table or subquery with the column `geometry_name` from [`as_mvt_geom`].
    as_mvt(rows, layer, geometry_name) = "st_asmvt({rows}, {layer}::text, 4096, {geometry_name}::text)";
    /// Aggregate rows into a Geobuf feature collection. Pass the rows as in [`as_mvt`].
    as_geobuf(rows, geometry_name) = "st_asgeobuf({rows}, {geometry_name}::text)";
    /// Aggregate rows into a FlatGeobuf file. Pass the rows as in [`as_mvt`].
    as_flatgeobuf(rows, with_index, geometry_name) =
        "st_asflatgeobuf({rows}, {with_index}::bool, {geometry_name}::text)";
}
