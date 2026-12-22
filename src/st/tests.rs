//! PostgreSQL parses every function here, and none of PostGIS's own is missing.

use std::collections::BTreeSet;

use laravel::config::database::ConnectionConfig;
use laravel::db::{self, AssertSqlSafe};
use laravel::testing::prelude::*;

/// Functions that are left out on purpose, with another function or type here that does the same.
const LEFT_OUT: &[(&str, &str)] = &[
    (
        "st_area2d st_length2d st_perimeter2d st_length2dspheroid",
        "`area`, `length`, and `perimeter`",
    ),
    (
        "st_asgeojson st_geomfromtext st_wkttosql st_wkbtosql st_gmltosql st_geographyfromtext st_geometryfromtext",
        "the one short name",
    ),
    (
        "st_linefromtext st_mlinefromtext st_mpointfromtext st_mpolyfromtext st_polyfromtext",
        "`geom_from_text`",
    ),
    (
        "st_pointfromtext st_polygonfromtext st_multilinestringfromtext st_multipointfromtext",
        "`geom_from_text`",
    ),
    ("st_multipolygonfromtext st_geomcollfromtext", "`geom_from_text`"),
    (
        "st_linefromwkb st_linestringfromwkb st_mlinefromwkb st_mpointfromwkb st_mpolyfromwkb",
        "`geom_from_wkb`",
    ),
    (
        "st_pointfromwkb st_polyfromwkb st_polygonfromwkb st_multilinefromwkb st_multipointfromwkb",
        "`geom_from_wkb`",
    ),
    ("st_multipolyfromwkb st_geomcollfromwkb", "`geom_from_wkb`"),
    ("st_makepoint st_makepointm", "`point` and its variants"),
    ("st_force3d", "`force_3d`, which is `st_force3dz`"),
    ("st_box2dfromgeohash", "`geom_from_geohash`"),
    (
        "st_cleangeometry st_numinteriorring st_symmetricdifference",
        "older names",
    ),
    ("st_combinebbox", "a part of `st_extent`"),
    ("st_estimatedextent st_findextent", "takes table names, not values"),
    (
        "st_fromflatgeobuf st_fromflatgeobuftotable",
        "returns the rows of a table",
    ),
];

fn postgis() -> Application {
    let url = std::env::var("LARAVEL_TEST_POSTGIS_URL").expect("LARAVEL_TEST_POSTGIS_URL names a database");
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(move |config, _| {
            config.database.default = "postgis".into();
            config.database.add_connection("postgis", ConnectionConfig::new(url));
        })
        .create()
}

/// The template with a column of the right type for each argument.
fn filled(template: &str, plain: &str) -> String {
    let mut sql = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        let (name, tail) = after.split_once('}').expect("an argument");
        let column = match name {
            "rows" | "row" if !tail.starts_with("::") => "t",
            "reference" if template.starts_with("st_asraster") => "t.raster",
            "geometry" | "point" if plain == "t.raster" => "t.shape",
            _ if tail.starts_with("::geo") || !tail.starts_with("::") => plain,
            _ if tail.starts_with("::text") => "t.words",
            _ => "null",
        };
        sql.push_str(before);
        sql.push_str(column);
        rest = tail;
    }
    sql + rest
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn postgres_knows_every_function() -> laravel::Result<()> {
    let app = postgis();
    app.scope(async || {
        let modules = [
            super::access::TEMPLATES,
            super::aggregate::TEMPLATES,
            super::construct::TEMPLATES,
            super::export::TEMPLATES,
            super::linear::TEMPLATES,
            super::measurement::TEMPLATES,
            super::predicate::TEMPLATES,
            super::process::TEMPLATES,
            super::transform::TEMPLATES,
            super::sfcgal::TEMPLATES,
        ];
        let geometry = modules.into_iter().flatten().map(|template| (template, "t.shape"));
        let raster = crate::raster::TEMPLATES.iter().map(|template| (template, "t.raster"));
        let source = "(select null::geometry as shape, null::raster as raster, null::text as words offset 0) t";

        let mut failures = Vec::new();
        for ((name, template), plain) in geometry.chain(raster) {
            let sql = format!("explain select {} from {source}", filled(template, plain));
            if let Err(error) = db::default_connection()?.query(AssertSqlSafe(sql)).select().await {
                failures.push(format!("{name}: {error}"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));

        let used: String = modules
            .into_iter()
            .flatten()
            .map(|(_, template)| format!("{template} "))
            .collect();
        let left_out: BTreeSet<&str> = LEFT_OUT.iter().flat_map(|(names, _)| names.split(' ')).collect();
        let known: Vec<String> = db::default_connection()?
            .query(
                r"select distinct proname::text from pg_proc
                join pg_depend on objid = pg_proc.oid and deptype = 'e'
                join pg_extension on pg_extension.oid = refobjid and extname = 'postgis'
                where proname like 'st\_%' order by 1",
            )
            .select_as()
            .await?;
        let missing: Vec<&String> = known
            .iter()
            .filter(|name| !used.contains(&format!("{name}(")) && !left_out.contains(name.as_str()))
            .collect();
        assert!(missing.is_empty(), "no function for {missing:?}");

        Ok(())
    })
    .await
}
