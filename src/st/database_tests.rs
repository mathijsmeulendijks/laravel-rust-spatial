//! Every function that MySQL or MariaDB has gives the answer that PostGIS gives.

use std::collections::BTreeSet;

use laravel::db::{self, Driver, Expr, col, expr};

use super::tests::support;
use crate::geometry::Shape as _;
use crate::{Bounds, Geography, Geometry, GeometryType, Point, raster, schema, st};

#[derive(Debug)]
enum Answer {
    /// A number, and how far from it an answer may be.
    Number(f64, f64),
    Count(i64),
    Yes(bool),
    Text(&'static str),
    Json(&'static str),
    Bytes(Vec<u8>),
    /// A geometry with these positions, in any order, and this SRID.
    Shape(&'static str),
    Null,
}
use Answer::{Bytes, Count, Json, Null, Number, Shape, Text, Yes};

/// The function, a call, and its answer. The databases without the function return an error.
type Check = (&'static str, Expr, Answer);

fn wkt(text: &str) -> Geometry {
    Geometry::from_wkt(text).unwrap()
}

fn exact(number: f64) -> Answer {
    Number(number, 1e-6)
}

fn measurements() -> Vec<Check> {
    let (amsterdam, berlin) = (
        Geography::new(Point::lon_lat(4.9, 52.37)),
        Geography::new(Point::lon_lat(13.4, 52.52)),
    );
    let (line, square) = (wkt("LINESTRING(0 0,3 4,10 4)"), wkt("POLYGON((0 0,4 0,4 4,0 4,0 0))"));
    let sphere = 576_003.680_015;
    vec![
        ("distance", st::distance(&line, Point::new(3.0, 8.0)), exact(4.0)),
        (
            "distance_on_sphere",
            st::distance_on_sphere(amsterdam, berlin),
            Number(sphere, 0.01),
        ),
        (
            "distance_sphere",
            st::distance_sphere(amsterdam.into_inner(), berlin.into_inner()),
            Number(sphere, 0.01),
        ),
        ("knn", st::knn(&line, Point::new(3.0, 8.0)), exact(4.0)),
        (
            "hausdorff_distance",
            st::hausdorff_distance(&line, wkt("LINESTRING(0 1,3 5,10 9)")),
            exact(5.0),
        ),
        ("area", st::area(&square), exact(16.0)),
        ("length", st::length(&line), exact(12.0)),
        (
            "area",
            st::area(st::buffer(Point::new(1.0, 2.0), 1.0)),
            Number(3.13, 0.02),
        ),
    ]
}

/// Coordinate systems, NULL, and empty results.
fn systems() -> Vec<Check> {
    let in_system = |text: &str, srid| Geometry::from_wkt(text).unwrap().with_srid(srid);
    let (a, b) = ("POLYGON((0 0,4 0,4 4,0 4,0 0))", "POLYGON((2 2,6 2,6 6,2 6,2 2))");
    let (left, right) = (in_system(a, 28992), in_system(b, 28992));
    let wide = in_system("POLYGON((0 50,20 50,20 60,0 60,0 50))", 4326);
    let low = in_system("POINT(10 50.1)", 4326);
    let above = in_system("POINT(10 60.2)", 4326);
    let null = || st::geometry(expr(db::raw!("null")));
    let is_null = |value: db::Condition| expr(db::raw!("(({value}) is null)"));
    let apart = || st::intersection(wkt("POINT(0 0)"), wkt("POINT(1 1)"));
    let with_crs = r#"{"type":"Point","coordinates":[1,2],"crs":{"type":"name","properties":{"name":"EPSG:28992"}}}"#;
    let without_crs = r#"{"type":"Point","coordinates":[1,2]}"#;
    vec![
        ("intersection", st::srid(st::intersection(&left, &right)), Count(28992)),
        ("union", st::srid(st::union(&left, &right)), Count(28992)),
        ("difference", st::srid(st::difference(&left, &right)), Count(28992)),
        (
            "sym_difference",
            st::srid(st::sym_difference(&left, &right)),
            Count(28992),
        ),
        ("convex_hull", st::srid(st::convex_hull(&left)), Count(28992)),
        ("buffer", st::srid(st::buffer(&left, 1.0)), Count(28992)),
        (
            "geography",
            st::srid(st::geography(Point::new(4.9, 52.37))),
            Count(4326),
        ),
        (
            "geom_from_geojson",
            st::srid(st::geom_from_geojson(with_crs)),
            Count(28992),
        ),
        (
            "geom_from_geojson",
            st::srid(st::geom_from_geojson(without_crs)),
            Count(4326),
        ),
        // PostGIS compares longitudes and latitudes on a flat plane...
        ("contains", expr(st::contains(&wide, &low)), Yes(true)),
        ("contains", expr(st::contains(&wide, &above)), Yes(false)),
        ("within", expr(st::within(&low, &wide)), Yes(true)),
        ("disjoint", expr(st::disjoint(&wide, &above)), Yes(true)),
        ("bbox_overlaps", expr(st::bbox_overlaps(&wide, &above)), Yes(false)),
        ("bbox_contains", expr(st::bbox_contains(&wide, &low)), Yes(true)),
        (
            "bbox_overlaps",
            expr(st::bbox_overlaps(
                &wide,
                st::set_srid(Bounds::new(0.0, 55.0, 1.0, 56.0), 4326),
            )),
            Yes(true),
        ),
        ("is_closed", is_null(st::is_closed(null())), Yes(true)),
        ("is_closed", expr(st::is_closed(wkt(a))), Yes(true)),
        ("is_closed", expr(st::is_closed(wkt("POINT(1 1)"))), Yes(true)),
        ("is_empty", is_null(st::is_empty(null())), Yes(true)),
        ("is_empty", expr(st::is_empty(apart())), Yes(true)),
        ("disjoint", expr(st::disjoint(apart(), wkt("POINT(1 1)"))), Yes(true)),
        ("disjoint", is_null(st::disjoint(null(), wkt("POINT(1 1)"))), Yes(true)),
        (
            "line_interpolate_points",
            st::line_interpolate_points(wkt("LINESTRING(0 0,10 0)"), 0.6),
            Shape("POINT(6 0)"),
        ),
    ]
}

/// In degrees, which MariaDB refuses.
fn geographies() -> Vec<Check> {
    let (amsterdam, berlin) = (
        Geography::new(Point::lon_lat(4.9, 52.37)),
        Geography::new(Point::lon_lat(13.4, 52.52)),
    );
    let route = Geography::new(wkt("LINESTRING(4.9 52.37,13.4 52.52)"));
    let meters = || Number(577_863.0, 2.0);
    vec![
        ("distance", st::distance(amsterdam, berlin), meters()),
        ("knn", st::knn(amsterdam, berlin), Number(577_000.0, 2_000.0)),
        ("length", st::length(route), meters()),
        ("dwithin", expr(st::dwithin(amsterdam, berlin, 578_000.0)), Yes(true)),
        ("dwithin", expr(st::dwithin(amsterdam, berlin, 577_000.0)), Yes(false)),
    ]
}

fn predicates() -> Vec<Check> {
    let square = wkt("POLYGON((0 0,4 0,4 4,0 4,0 0))");
    let inside = wkt("POLYGON((0 0,2 0,2 2,0 2,0 0))");
    let next = wkt("POLYGON((4 0,8 0,8 4,4 4,4 0))");
    let across = wkt("POLYGON((2 2,6 2,6 6,2 6,2 2))");
    let far = wkt("POLYGON((20 20,21 20,21 21,20 20))");
    let (corner, middle) = (Point::new(0.0, 0.0), Point::new(1.0, 1.0));
    let road = wkt("LINESTRING(-1 1,5 1)");
    let (amsterdam, berlin) = (
        Geography::new(Point::lon_lat(4.9, 52.37)),
        Geography::new(Point::lon_lat(13.4, 52.52)),
    );
    let mut checks: Vec<Check> = Vec::new();
    for (function, condition, answer) in [
        ("intersects", st::intersects(&square, &next), true),
        ("intersects", st::intersects(&square, &far), false),
        ("disjoint", st::disjoint(&square, &far), true),
        ("disjoint", st::disjoint(&square, &next), false),
        ("contains", st::contains(&square, middle), true),
        ("contains", st::contains(&square, corner), false),
        ("within", st::within(&inside, &square), true),
        ("within", st::within(corner, &square), false),
        ("crosses", st::crosses(&road, &square), true),
        ("touches", st::touches(&square, &next), true),
        ("touches", st::touches(&square, &across), false),
        (
            "equals",
            st::equals(&square, wkt("POLYGON((4 4,0 4,0 0,4 0,4 4))")),
            true,
        ),
        ("overlaps", st::overlaps(&square, &across), true),
        ("overlaps", st::overlaps(&square, &next), false),
        ("overlaps", st::overlaps(&square, &inside), false),
        ("relate", st::relate(&square, &next, "T********"), false),
        ("relate", st::relate(&square, &inside, "T*****FF*"), true),
        ("dwithin", st::dwithin(corner, Point::new(3.0, 4.0), 5.0), true),
        ("dwithin", st::dwithin(corner, Point::new(3.0, 4.0), 4.9), false),
        (
            "dwithin_on_sphere",
            st::dwithin_on_sphere(amsterdam, berlin, 576_004.0),
            true,
        ),
        (
            "dwithin_on_sphere",
            st::dwithin_on_sphere(amsterdam, berlin, 576_003.0),
            false,
        ),
        ("bbox_overlaps", st::bbox_overlaps(&square, &next), true),
        (
            "bbox_overlaps",
            st::bbox_overlaps(&square, Bounds::new(9.0, 9.0, 10.0, 10.0)),
            false,
        ),
        ("bbox_contains", st::bbox_contains(&square, &inside), true),
        ("bbox_contains", st::bbox_contains(&square, corner), true),
        ("bbox_contains", st::bbox_contains(&inside, &square), false),
        ("bbox_within", st::bbox_within(&inside, &square), true),
        ("bbox_within", st::bbox_within(corner, &square), true),
        ("bbox_equals", st::bbox_equals(&square, &square), true),
        ("bbox_equals", st::bbox_equals(&square, &inside), false),
        ("is_valid", st::is_valid(wkt("POLYGON((0 0,2 2,2 0,0 2,0 0))")), false),
        ("is_valid", st::is_valid(&square), true),
        ("is_empty", st::is_empty(&square), false),
        ("is_simple", st::is_simple(wkt("LINESTRING(0 0,2 2,2 0,0 2)")), false),
        ("is_closed", st::is_closed(wkt("LINESTRING(0 0,2 2,2 0,0 0)")), true),
        ("is_ring", st::is_ring(wkt("LINESTRING(0 0,2 2,2 0,0 0)")), true),
        ("is_ring", st::is_ring(&road), false),
    ] {
        checks.push((function, expr(condition), Yes(answer)));
    }
    checks
}

fn access() -> Vec<Check> {
    let here = Point::lon_lat(4.9, 52.37);
    let line = wkt("LINESTRING(0 0,3 4,10 4)");
    let pierced = wkt("POLYGON((0 0,4 0,4 4,0 4,0 0),(1 1,2 1,2 2,1 1))");
    let points = wkt("MULTIPOINT(1 1,2 2)");
    vec![
        ("x", st::x(here), exact(4.9)),
        ("y", st::y(here), exact(52.37)),
        ("x", st::x(Point::new(7.0, 8.0).with_srid(28992)), exact(7.0)),
        ("geometry_type", st::geometry_type(&line), Text("ST_LineString")),
        (
            "geometry_type",
            st::geometry_type(wkt("GEOMETRYCOLLECTION(POINT(1 1))")),
            Text("ST_GeometryCollection"),
        ),
        ("srid", st::srid(here), Count(4326)),
        ("dimension", st::dimension(&pierced), Count(2)),
        ("num_points", st::num_points(&line), Count(3)),
        ("num_interior_rings", st::num_interior_rings(&pierced), Count(1)),
        ("num_geometries", st::num_geometries(&line), Count(1)),
        ("num_geometries", st::num_geometries(&points), Count(2)),
        ("geometry_n", st::geometry_n(&points, 2), Shape("POINT(2 2)")),
        (
            "geometry_n",
            st::geometry_n(&line, 1),
            Shape("LINESTRING(0 0,3 4,10 4)"),
        ),
        ("geometry_n", st::geometry_n(&line, 2), Null),
        ("point_n", st::point_n(&line, 2), Shape("POINT(3 4)")),
        ("point_n", st::point_n(&line, -1), Shape("POINT(10 4)")),
        ("point_n", st::point_n(&line, 9), Null),
        (
            "interior_ring_n",
            st::interior_ring_n(&pierced, 1),
            Shape("LINESTRING(1 1,2 1,2 2,1 1)"),
        ),
        (
            "exterior_ring",
            st::exterior_ring(&pierced),
            Shape("LINESTRING(0 0,4 0,4 4,0 4,0 0)"),
        ),
        ("start_point", st::start_point(&line), Shape("POINT(0 0)")),
        ("end_point", st::end_point(&line), Shape("POINT(10 4)")),
        (
            "envelope",
            st::envelope(&line),
            Shape("POLYGON((0 0,10 0,10 4,0 4,0 0))"),
        ),
        ("boundary", st::boundary(&line), Shape("MULTIPOINT(0 0,10 4)")),
    ]
}

fn formats() -> Vec<Check> {
    let here = Point::lon_lat(4.9, 52.37);
    let local = Point::new(1.0, 2.0).with_srid(28992);
    let json = r#"{"type":"Point","coordinates":[4.9,52.37]}"#;
    let crs = r#"{"type":"Point","crs":{"type":"name","properties":{"name":"EPSG:28992"}},"coordinates":[1,2]}"#;
    vec![
        (
            "geometry",
            st::geometry(Geography::new(here)),
            Shape("SRID=4326;POINT(4.9 52.37)"),
        ),
        ("geography", st::geography(here), Shape("SRID=4326;POINT(4.9 52.37)")),
        ("point", st::point(1.5, 2), Shape("POINT(1.5 2)")),
        (
            "point_with_srid",
            st::point_with_srid(4.9, 52.37, 4326),
            Shape("SRID=4326;POINT(4.9 52.37)"),
        ),
        (
            "make_envelope",
            st::make_envelope(3.0, 50.0, 7.0, 53.0, 4326),
            Shape("SRID=4326;POLYGON((3 50,7 50,7 53,3 53,3 50))"),
        ),
        (
            "geom_from_text",
            st::geom_from_text("POINT(4.9 52.37)", 4326),
            Shape("SRID=4326;POINT(4.9 52.37)"),
        ),
        (
            "geom_from_wkb",
            st::geom_from_wkb(here.to_wkb(), 4326),
            Shape("SRID=4326;POINT(4.9 52.37)"),
        ),
        (
            "geom_from_geojson",
            st::geom_from_geojson(json),
            Shape("SRID=4326;POINT(4.9 52.37)"),
        ),
        (
            "point_from_geohash",
            st::srid(st::point_from_geohash("u173zt8j")),
            Count(0),
        ),
        (
            "point_from_geohash",
            st::x(st::point_from_geohash("u173zt8j")),
            Number(4.9, 0.001),
        ),
        ("as_text", st::as_text(here), Text("POINT(4.9 52.37)")),
        ("as_binary", st::as_binary(here), Bytes(here.to_wkb())),
        ("as_geojson", st::as_geojson(here), Json(json)),
        ("as_geojson", st::as_geojson(local), Json(crs)),
        (
            "as_geojson_with_digits",
            st::as_geojson_with_digits(here, 1),
            Json(r#"{"type":"Point","coordinates":[4.9,52.4]}"#),
        ),
        (
            "geohash_with_length",
            st::geohash_with_length(here, 8),
            Text("u173zt8j"),
        ),
        (
            "set_srid",
            st::set_srid(Point::new(4.9, 52.37), 4326),
            Shape("SRID=4326;POINT(4.9 52.37)"),
        ),
        ("transform", st::x(st::transform(here, 3857)), Number(545_465.505, 0.01)),
        ("transform", st::y(st::transform(here, 28992)), Number(487_013.8, 1.0)),
    ]
}

fn processing() -> Vec<Check> {
    let line = wkt("LINESTRING(0 0,3 4,10 4)");
    let square = wkt("POLYGON((0 0,4 0,4 4,0 4,0 0))");
    let next = wkt("POLYGON((4 0,8 0,8 4,4 4,4 0))");
    let across = wkt("POLYGON((2 2,6 2,6 6,2 6,2 2))");
    vec![
        (
            "intersection",
            st::intersection(&square, &across),
            Shape("POLYGON((2 2,4 2,4 4,2 4,2 2))"),
        ),
        (
            "difference",
            st::difference(&square, &across),
            Shape("POLYGON((0 0,4 0,4 2,2 2,2 4,0 4,0 0))"),
        ),
        (
            "sym_difference",
            st::area(st::sym_difference(&square, &across)),
            exact(24.0),
        ),
        ("union", st::area(st::union(&square, &next)), exact(32.0)),
        (
            "convex_hull",
            st::convex_hull(&line),
            Shape("POLYGON((0 0,10 4,3 4,0 0))"),
        ),
        (
            "buffer",
            expr(st::intersects(st::buffer(&line, 1.0), Point::new(3.0, 4.5))),
            Yes(true),
        ),
        ("centroid", st::centroid(&square), Shape("POINT(2 2)")),
        (
            "point_on_surface",
            expr(st::intersects(st::point_on_surface(&square), &square)),
            Yes(true),
        ),
        (
            "simplify",
            st::simplify(wkt("LINESTRING(0 0,5 0.1,10 0)"), 1.0),
            Shape("LINESTRING(0 0,10 0)"),
        ),
        (
            "line_interpolate_point",
            st::line_interpolate_point(&line, 0.5),
            Shape("POINT(4 4)"),
        ),
        (
            "line_interpolate_points",
            st::line_interpolate_points(&line, 0.5),
            Shape("MULTIPOINT(4 4,10 4)"),
        ),
    ]
}

fn aggregates() -> Vec<Check> {
    vec![
        ("collect_agg", st::collect_agg(col("g")), Shape("MULTIPOINT(1 2,3 5)")),
        ("extent", st::extent(col("g")), Shape("POLYGON((1 2,3 2,3 5,1 5,1 2))")),
    ]
}

const BUILDERS: [fn() -> Vec<Check>; 8] = [
    measurements,
    systems,
    geographies,
    predicates,
    access,
    formats,
    processing,
    aggregates,
];

/// Whether MariaDB gave our error instead of an answer that differs from the other databases.
fn is_refusal(error: &laravel::Error) -> bool {
    let error = error.to_string();
    error.contains("DOUBLE value is out of range") && error.contains("('MariaDB ")
}

/// The positions, rounded and sorted, because databases start a ring somewhere else.
fn positions(geometry: &Geometry) -> Vec<(i64, i64)> {
    let mut all = Vec::new();
    #[allow(clippy::cast_possible_truncation, reason = "the positions are small")]
    geometry
        .tree()
        .each_coord(&mut |coord| all.push(((coord.x * 1e6).round() as i64, (coord.y * 1e6).round() as i64)));
    all.sort_unstable();
    all.dedup();
    all
}

async fn verify(call: Expr, answer: &Answer) -> laravel::Result<Result<(), String>> {
    let (a, b) = (st::value(Point::new(1.0, 2.0)), st::value(Point::new(3.0, 5.0)));
    let query = db::table(db::raw!("(select {a} as g union all select {b}) as t"));
    let query = if matches!(answer, Shape(text) if text.contains("3 5")) {
        query
    } else {
        query.limit(1)
    };
    let query = query.select([call.alias("answer")]);
    let compare = |same: bool, theirs: String| if same { Ok(()) } else { Err(theirs) };
    Ok(match answer {
        Number(ours, margin) => {
            let theirs: Option<f64> = query.value("answer").await?;
            compare(
                theirs.is_some_and(|theirs| (theirs - ours).abs() <= *margin),
                format!("{theirs:?}"),
            )
        }
        Count(ours) => {
            let theirs: Option<i64> = query.value("answer").await?;
            compare(theirs == Some(*ours), format!("{theirs:?}"))
        }
        Yes(ours) => {
            let theirs: Option<bool> = query.value("answer").await?;
            compare(theirs == Some(*ours), format!("{theirs:?}"))
        }
        Text(ours) => {
            let theirs: Option<String> = query.value("answer").await?;
            compare(theirs.as_deref() == Some(ours), format!("{theirs:?}"))
        }
        Json(ours) => {
            let theirs: Option<String> = query.value("answer").await?;
            let read = |text: &str| Geometry::from_geojson(&serde_json::from_str(text).unwrap()).unwrap();
            compare(theirs.as_deref().map(read) == Some(read(ours)), format!("{theirs:?}"))
        }
        Bytes(ours) => {
            let theirs: Option<Vec<u8>> = query.value("answer").await?;
            compare(theirs.as_ref() == Some(ours), format!("{theirs:?}"))
        }
        Shape(ours) => {
            let (ours, theirs): (_, Option<Geometry>) = (wkt(ours), query.value("answer").await?);
            let same = theirs.as_ref().is_some_and(|theirs| {
                theirs.kind() == ours.kind() && theirs.srid() == ours.srid() && positions(theirs) == positions(&ours)
            });
            compare(same, theirs.map_or_else(|| "null".into(), |theirs| theirs.to_ewkt()))
        }
        Null => {
            let theirs: Option<Vec<u8>> = query.value::<Option<Vec<u8>>>("answer").await?.flatten();
            compare(theirs.is_none(), format!("{theirs:?}"))
        }
    })
}

fn templates() -> impl Iterator<Item = &'static super::Template> {
    super::tests::MODULES.iter().copied().flatten().chain(raster::TEMPLATES)
}

async fn answers(variable: &str) -> laravel::Result<()> {
    let app = support::app_on([support::create(variable, "laravel_spatial_answers").await?]);
    app.scope(async || {
        let driver = db::default_connection()?.driver();
        db::transaction(async |tx| schema::create_extension(tx).await).await?;
        let mut failures = Vec::new();
        for build in BUILDERS {
            for (function, call, answer) in build() {
                let known = templates().find(|template| template.name == function).unwrap();
                let has = driver == Driver::Postgres || known.others.iter().any(|(other, _)| *other == driver);
                match verify(call, &answer).await {
                    Ok(Ok(())) if has => {}
                    Ok(theirs) => failures.push(format!("{function}: {theirs:?} instead of {answer:?}")),
                    Err(error) if !has && format!("{error:#}").contains("has no function for") => {}
                    Err(error) if is_refusal(&error) => {}
                    Err(error) => failures.push(format!("{function}: {error:#}")),
                }
            }
        }
        assert!(failures.is_empty(), "{driver:?}\n{}", failures.join("\n"));
        Ok(())
    })
    .await
}

/// Shapes that touch, cover, and cross each other in ways that databases disagree on.
const NEIGHBORS: &[&str] = &[
    "POINT(0 0)",
    "POINT(2 0)",
    "POINT(1 1)",
    "POINT(4 4)",
    "POINT(9 9)",
    "MULTIPOINT(0 0,1 1)",
    "MULTIPOINT(1 1,9 9)",
    "LINESTRING(0 0,4 0)",
    "LINESTRING(1 0,3 0)",
    "LINESTRING(-1 1,5 1)",
    "LINESTRING(1 1,3 3)",
    "LINESTRING(0 0,4 4)",
    "LINESTRING(4 4,8 8)",
    "LINESTRING(0 0,2 0,2 2,0 0)",
    "MULTILINESTRING((0 0,1 1),(8 8,9 9))",
    "POLYGON((0 0,4 0,4 4,0 4,0 0))",
    "POLYGON((4 4,0 4,0 0,4 0,4 4))",
    "POLYGON((0 0,2 0,2 2,0 2,0 0))",
    "POLYGON((1 1,3 1,3 3,1 3,1 1))",
    "POLYGON((4 0,8 0,8 4,4 4,4 0))",
    "POLYGON((4 4,8 4,8 8,4 8,4 4))",
    "POLYGON((2 2,6 2,6 6,2 6,2 2))",
    "POLYGON((0 0,4 0,4 4,0 4,0 0),(1 1,3 1,3 3,1 3,1 1))",
    "MULTIPOLYGON(((0 0,1 0,1 1,0 0)),((8 8,9 8,9 9,8 8)))",
];

/// The predicates of every pair, and their distance. `None` is a refusal.
async fn relations(connection: &str) -> laravel::Result<Vec<(String, Option<f64>)>> {
    type Predicate = fn(Geometry, Geometry) -> db::Condition;
    const PREDICATES: [(&str, Predicate); 12] = [
        ("intersects", st::intersects),
        ("disjoint", st::disjoint),
        ("contains", st::contains),
        ("within", st::within),
        ("touches", st::touches),
        ("equals", st::equals),
        ("overlaps", st::overlaps),
        ("crosses", st::crosses),
        ("bbox_overlaps", st::bbox_overlaps),
        ("bbox_contains", st::bbox_contains),
        ("bbox_within", st::bbox_within),
        ("bbox_equals", st::bbox_equals),
    ];
    db::using_connection(connection, async {
        let mut all = Vec::new();
        for (left, right) in NEIGHBORS.iter().flat_map(|a| NEIGHBORS.iter().map(move |b| (a, b))) {
            let (a, b) = (wkt(left), wkt(right));
            let mut calls: Vec<(&str, Expr)> = PREDICATES
                .iter()
                .map(|(name, predicate)| {
                    let holds = predicate(a.clone(), b.clone());
                    (*name, db::raw!("case when {holds} then 1e0 else 0e0 end").into())
                })
                .collect();
            calls.push(("distance", st::distance(&a, &b)));
            // One row for each function, or one query when MariaDB refuses some of them...
            let row = |(name, call): &(&str, Expr)| {
                db::table(db::raw!("(select 1) as t")).select([expr(*name).alias("name"), call.clone().alias("answer")])
            };
            let rows: Vec<(String, Option<f64>)> = match db::union_all(calls.iter().map(row)).get().await {
                Ok(rows) => rows,
                Err(error) if is_refusal(&error) => {
                    let mut rows = Vec::new();
                    for call in &calls {
                        rows.push(match row(call).value::<f64>("answer").await {
                            Ok(answer) => (call.0.to_owned(), answer),
                            Err(error) if is_refusal(&error) => (call.0.to_owned(), None),
                            Err(error) => return Err(error),
                        });
                    }
                    rows
                }
                Err(error) => return Err(error),
            };
            all.extend(
                rows.into_iter()
                    .map(|(name, answer)| (format!("{name}: {left}, {right}"), answer)),
            );
        }
        Ok(all)
    })
    .await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL, LARAVEL_TEST_MYSQL_URL, and LARAVEL_TEST_MARIADB_URL"]
async fn databases_agree_on_every_pair() -> laravel::Result<()> {
    let app = support::app_on([
        support::create(support::POSTGIS, "laravel_spatial_pairs").await?,
        support::create(support::MYSQL, "laravel_spatial_pairs").await?,
        support::create(support::MARIADB, "laravel_spatial_pairs").await?,
    ]);
    app.scope(async || {
        db::transaction(async |tx| schema::create_extension(tx).await).await?;
        let expected = relations("0").await?;
        let mut differences = Vec::new();
        for (connection, database) in [("1", "MySQL"), ("2", "MariaDB")] {
            for (theirs, ours) in relations(connection).await?.iter().zip(&expected) {
                assert_eq!(theirs.0, ours.0);
                let refused = theirs.1.is_none() && database == "MariaDB";
                if !refused && !matches!((theirs.1, ours.1), (Some(a), Some(b)) if (a - b).abs() < 1e-9) {
                    differences.push(format!("{database}, {theirs:?} instead of {ours:?}"));
                }
            }
        }
        assert!(
            differences.is_empty(),
            "{} differ\n{}",
            differences.len(),
            differences.join("\n")
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL, LARAVEL_TEST_MYSQL_URL, and LARAVEL_TEST_MARIADB_URL"]
async fn two_coordinate_systems_are_an_error() -> laravel::Result<()> {
    type Call = fn(Geometry, Geometry) -> Expr;
    const CALLS: [(&str, Call); 7] = [
        ("intersects", |a, b| expr(st::intersects(a, b))),
        ("contains", |a, b| expr(st::contains(a, b))),
        ("disjoint", |a, b| expr(st::disjoint(a, b))),
        ("equals", |a, b| expr(st::equals(a, b))),
        ("distance", |a, b| st::distance(a, b)),
        ("dwithin", |a, b| expr(st::dwithin(a, b, 1.0))),
        ("intersection", |a, b| st::intersection(a, b)),
    ];
    let app = support::app_on([
        support::create(support::POSTGIS, "laravel_spatial_systems").await?,
        support::create(support::MYSQL, "laravel_spatial_systems").await?,
        support::create(support::MARIADB, "laravel_spatial_systems").await?,
    ]);
    app.scope(async || {
        db::transaction(async |tx| schema::create_extension(tx).await).await?;
        for connection in ["0", "1", "2"] {
            db::using_connection(connection, async {
                for (name, call) in CALLS {
                    let call = call(wkt("POINT(1 1)"), wkt("POINT(1 1)").with_srid(28992));
                    let query = db::table(db::raw!("(select 1) as t")).select([call.alias("answer")]);
                    let error = format!("{:#}", query.value::<Vec<u8>>("answer").await.unwrap_err());
                    assert!(
                        error.contains("SRID") || error.contains("srid") || error.contains("two coordinate systems"),
                        "{connection} {name}: {error}"
                    );
                }
                Ok::<_, laravel::Error>(())
            })
            .await?;
        }
        Ok(())
    })
    .await
}

#[test]
fn every_function_of_another_database_is_checked() {
    let checked: BTreeSet<&str> = BUILDERS
        .iter()
        .flat_map(|build| build())
        .map(|(function, ..)| function)
        .collect();
    let missing: Vec<&str> = templates()
        .filter(|template| !template.others.is_empty() && !checked.contains(template.name))
        .map(|template| template.name)
        .collect();
    assert!(missing.is_empty(), "no check for {missing:?}");
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn postgis_gives_the_answers() -> laravel::Result<()> {
    answers(support::POSTGIS).await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_MYSQL_URL"]
async fn mysql_gives_the_answers() -> laravel::Result<()> {
    answers(support::MYSQL).await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_MARIADB_URL"]
async fn mariadb_gives_the_answers() -> laravel::Result<()> {
    answers(support::MARIADB).await
}
