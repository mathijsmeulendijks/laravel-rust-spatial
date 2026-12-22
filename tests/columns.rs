//! Columns, compared with what PostGIS itself makes of the same geometries.

#![allow(missing_docs, reason = "models are public")]

mod support;

use laravel::db::{self, AssertSqlSafe, col};
use laravel::model::{create, model, update};
use laravel_rust_postgis::raster::{self, Band, Pixels, Placement, Raster};
use laravel_rust_postgis::schema::{self, PostgisBlueprint, Spatial, SpatialIndex};
use laravel_rust_postgis::{
    Bounds, Geography, Geometry, GeometryArray, GeometryType, LineString, MultiPolygon, Point, Polygon, st,
};

const KINDS: &[&str] = &[
    "POINT(1 2)",
    "POINT Z (1 2 3)",
    "POINT M (1 2 4)",
    "POINT ZM (1 2 3 4)",
    "LINESTRING(0 0,1.5 -2.25)",
    "LINESTRING ZM (0 0 1 2,1 1 3 4)",
    "POLYGON((0 0,4 0,4 4,0 0),(2 1,3 1,3 2,2 1))",
    "MULTIPOINT((0 0),(1 1))",
    "MULTILINESTRING((0 0,1 1),(2 2,3 3))",
    "MULTIPOLYGON(((0 0,1 0,1 1,0 0)),((5 5,6 5,6 6,5 5)))",
    "GEOMETRYCOLLECTION(POINT(0 0),LINESTRING(0 0,1 1),GEOMETRYCOLLECTION(POINT(2 2)))",
    "CIRCULARSTRING(0 0,1 1,2 0)",
    "COMPOUNDCURVE(CIRCULARSTRING(0 0,1 1,2 0),(2 0,3 0))",
    "CURVEPOLYGON(CIRCULARSTRING(0 0,4 0,4 4,0 4,0 0),(1 1,3 3,3 1,1 1))",
    "MULTICURVE((0 0,5 5),CIRCULARSTRING(4 0,4 4,8 4))",
    "MULTISURFACE(CURVEPOLYGON(CIRCULARSTRING(0 0,4 0,4 4,0 4,0 0)),((10 10,14 12,11 10,10 10)))",
    "POLYHEDRALSURFACE Z (((0 0 0,0 0 1,0 1 1,0 0 0)),((0 0 0,0 1 0,1 0 0,0 0 0)))",
    "TIN Z (((0 0 0,0 0 1,0 1 0,0 0 0)),((0 0 0,0 1 0,1 1 0,0 0 0)))",
    "TRIANGLE((0 0,0 9,9 0,0 0))",
    "POINT EMPTY",
    "POLYGON EMPTY",
    "MULTIPOLYGON EMPTY",
    "GEOMETRYCOLLECTION EMPTY",
];

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn postgis_agrees_on_every_kind() -> laravel::Result<()> {
    let app = support::app("laravel_postgis_kinds").await?;
    app.scope(async || {
        db::query!("create extension postgis").statement().await?;
        for text in KINDS {
            let geometry = Geometry::from_wkt(text)?.with_srid(28992);
            let (wkt, ewkt, ewkb, wkb) = (geometry.to_wkt(), geometry.to_ewkt(), geometry.to_ewkb(), geometry.to_wkb());

            // The bytes, both forms of text, and the value bound as it is, are the same to PostGIS...
            let row = db::query!(
                "select st_asewkb(g) = {ewkb}, st_asbinary(g) = {wkb}, st_asewkt(st_geomfromewkt({ewkt})) = st_asewkt(g),
                    st_asbinary(st_geomfromtext({wkt})) = {wkb}, st_astext(g), g
                from (select {geometry}::geometry as g) t"
            )
            .select_one_as::<(bool, bool, bool, bool, String, Geometry)>()
            .await?
            .unwrap();
            assert_eq!((row.0, row.1, row.2, row.3), (true, true, true, true), "{text}");
            assert_eq!(row.4, *text);
            assert_eq!(row.5, geometry);
        }

        // GeoJSON goes both ways too...
        for text in KINDS.iter().take(11).filter(|text| !text.contains('M') || text.starts_with("MULTI")) {
            let geometry = Geometry::from_wkt(text)?.with_srid(4326);
            let json = geometry.to_geojson()?.to_string();
            let theirs = db::query!("select st_asgeojson({geometry}), st_geomfromgeojson({json})")
                .select_one_as::<(String, Geometry)>()
                .await?
                .unwrap();
            assert_eq!(Geometry::from_geojson(&serde_json::from_str(&theirs.0)?)?, geometry);
            assert_eq!(theirs.1, geometry);
        }
        Ok(())
    })
    .await
}

/// Shapes that are easily let through or refused by mistake.
const EDGE_CASES: &[&str] = &[
    "LINESTRING(0 0)",
    "LINESTRING(0 0,0 0)",
    "CIRCULARSTRING(0 0)",
    "CIRCULARSTRING(0 0,1 1)",
    "CIRCULARSTRING(0 0,1 1,2 2,3 3)",
    "POLYGON(EMPTY)",
    "POLYGON((0 0,1 1,0 0))",
    "POLYGON((0 0,1 0,1 1,0 1))",
    "POLYGON((0 0,0 0,0 0,0 0))",
    "POLYGON((NaN NaN,1 0,1 1,NaN NaN))",
    "POLYGON((0 0,4 0,4 4,0 0),(1 1,2 1,2 2,1 2))",
    "POLYGON Z((0 0 0,1 0 0,1 1 0,0 0 5))",
    "POLYGON M((0 0 0,1 0 0,1 1 0,0 0 5))",
    "MULTIPOLYGON Z(((0 0 0,1 0 0,1 1 0,0 0 5)))",
    "MULTIPOLYGON(EMPTY,((0 0,1 0,1 1,0 0)))",
    "MULTILINESTRING((0 0))",
    "MULTILINESTRING(EMPTY,(0 0,1 1))",
    "MULTIPOINT(NaN NaN,1 1)",
    "MULTIPOINT((0 0),EMPTY)",
    "TRIANGLE((0 0,1 0,0 1,5 5))",
    "TRIANGLE((0 0,1 0,1 1,0 1,0 0))",
    "TRIANGLE Z((0 0 0,1 0 0,0 1 0,0 0 5))",
    "TRIANGLE M((0 0 0,1 0 0,0 1 0,0 0 5))",
    "TIN(((0 0,1 0,0 1,0 0)),EMPTY)",
    "TIN Z(((0 0 0,1 0 0,0 1 0,0 0 5)))",
    "POLYHEDRALSURFACE(((0 0,1 0,0 1,0 0)),EMPTY)",
    "POLYHEDRALSURFACE Z(((0 0 0,1 0 0,0 1 0,0 0 5)))",
    "POLYHEDRALSURFACE M(((0 0 0,1 0 0,0 1 0,0 0 5)))",
    "COMPOUNDCURVE((0 0,1 1),(5 5,6 6))",
    "COMPOUNDCURVE((0 0,1 1),(1 1,6 6))",
    "COMPOUNDCURVE((0 0,1 1),EMPTY)",
    "COMPOUNDCURVE(EMPTY,(0 0,1 1))",
    "COMPOUNDCURVE(EMPTY)",
    "COMPOUNDCURVE Z((0 0 0,1 1 0),(1 1 5,6 6 0))",
    "CURVEPOLYGON(EMPTY)",
    "CURVEPOLYGON((0 0,1 0,1 1,0 1))",
    "CURVEPOLYGON((0 0,1 1,0 0))",
    "CURVEPOLYGON(CIRCULARSTRING(0 0,1 1,0 0))",
    "CURVEPOLYGON(CIRCULARSTRING(0 0,1 1,2 0))",
    "CURVEPOLYGON(COMPOUNDCURVE((0 0,1 1),(1 1,2 0)))",
    "CURVEPOLYGON(COMPOUNDCURVE((0 0,1 1),(1 1,0 0)))",
    "CURVEPOLYGON Z((0 0 0,1 0 0,1 1 0,0 0 5))",
    "CURVEPOLYGON M((0 0 0,1 0 0,1 1 0,0 0 5))",
    "TRIANGLE ZM((0 0 0 0,1 0 0 0,0 1 0 0,0 0 0 5))",
    "TIN ZM(((0 0 0 0,1 0 0 0,0 1 0 0,0 0 0 5)))",
    "POLYHEDRALSURFACE ZM(((0 0 0 0,1 0 0 0,0 1 0 0,0 0 0 5)))",
    "CURVEPOLYGON ZM((0 0 0 0,1 0 0 0,0 1 0 0,0 0 0 5))",
    "POLYGON ZM((0 0 0 0,1 0 0 0,0 1 0 0,0 0 0 5))",
    "TIN M(((0 0 0,1 0 0,0 1 0,0 0 5)))",
    "POLYHEDRALSURFACE(((0 0,1 0,0 1,0 0),(0 0,1 0,0 1,0 0)))",
    "CURVEPOLYGON M(CIRCULARSTRING M(0 0 0,1 1 0,0 0 5))",
    "COMPOUNDCURVE M((0 0 0,1 1 0),(1 1 5,6 6 0))",
    "CURVEPOLYGON Z(CIRCULARSTRING Z(0 0 0,1 1 0,0 0 5))",
    "CURVEPOLYGON M(COMPOUNDCURVE M((0 0 0,1 1 0),(1 1 0,0 0 5)))",
    "CURVEPOLYGON Z(COMPOUNDCURVE Z((0 0 0,1 1 0),(1 1 0,0 0 5)))",
    "MULTICURVE((0 0))",
    "MULTICURVE(EMPTY,(0 0,1 1))",
    "MULTISURFACE(((0 0,1 0,1 1,0 1)))",
    "GEOMETRYCOLLECTION(LINESTRING(0 0))",
    "GEOMETRYCOLLECTION(POINT(1 2),POINT Z(1 2 3))",
    "POINT(+1 2)",
    "POINT(inf 1)",
    "POINT(1e308 -1e-308)",
    "SRID=-1;POINT(1 2)",
];

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn postgis_refuses_the_same_text() -> laravel::Result<()> {
    let app = support::app("laravel_postgis_text").await?;
    app.scope(async || {
        db::query!("create extension postgis").statement().await?;
        let mut differences = Vec::new();
        for text in EDGE_CASES {
            let text = text.to_string();
            let theirs = db::query!("select {text}::text::geometry").scalar::<Geometry>().await;
            match (theirs, Geometry::from_wkt(&text)) {
                (Ok(theirs), Ok(ours)) if theirs.as_ref().map(GeometryType::to_ewkb) == Some(ours.to_ewkb()) => {}
                (Err(_), Err(_)) => {}
                (theirs, ours) => differences.push(format!(
                    "{text}: {:?} but {ours:?}",
                    theirs.map_err(|error| error.to_string())
                )),
            }
        }
        assert!(differences.is_empty(), "{}", differences.join("\n"));
        Ok(())
    })
    .await
}

#[model]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub position: Geography<Point>,
    pub outline: Option<Polygon>,
    pub shape: Option<Geometry>,
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn models_and_migrations_have_spatial_columns() -> laravel::Result<()> {
    let app = support::app("laravel_postgis_columns").await?;
    app.scope(async || {
        db::transaction(async |tx| {
            schema::create_extension(tx).await?;
            tx.schema()
                .create("places", |table| {
                    table.id();
                    table.string("name");
                    table.spatial("position", Spatial::geography::<Point>().srid(4326)).spatial_index();
                    table.spatial("outline", Spatial::geometry::<Polygon>().srid(28992)).nullable();
                    table.raw_column("shape", "geometry").nullable();
                    table.spatial_index_using("outline", SpatialIndex::SpGist);
                    table.spatial_index_using("shape", SpatialIndex::Brin);
                    table.spatial_index_using("shape", SpatialIndex::Gist).name("shape_gist");
                })
                .await
        })
        .await?;
        let types: Vec<String> = db::query!(
            "select format_type(atttypid, atttypmod) from pg_attribute
            where attrelid = 'places'::regclass and attnum > 2 order by attnum"
        )
        .select_as()
        .await?;
        assert_eq!(types, ["geography(Point,4326)", "geometry(Polygon,28992)", "geometry"]);
        let methods: Vec<String> = db::query!(
            "select amname::text from pg_index join pg_class on pg_class.oid = indexrelid join pg_am on pg_am.oid = relam
            where indrelid = 'places'::regclass and not indisprimary order by 1"
        )
        .select_as()
        .await?;
        assert_eq!(methods, ["brin", "gist", "gist", "spgist"]);

        let square = Polygon::new([(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (0.0, 0.0)])?.with_srid(28992);
        let mut place = create!(Place {
            name: "Office",
            position: Geography::new(Point::new(4.9, 52.37)),
            outline: Some(square.clone()),
            shape: None,
        })
        .await?;
        assert_eq!(place.position.srid(), 4326);

        let line: Geometry = LineString::new([(0.0, 0.0), (1.0, 1.0)])?.into();
        update!(place { shape: Some(line.clone()), outline: None }).await?;
        let found = Place::find(place.id).await?.unwrap();
        assert_eq!((found.position, found.outline, found.shape), (place.position, None, Some(line.clone())));
        assert_eq!(Place::query().filter(Place::position.eq(place.position)).count().await?, 1);
        assert_eq!(Place::query().filter(Place::outline.is_null()).count().await?, 1);
        assert_eq!(
            Place::query().filter(Place::shape.is_in([line.clone(), Point::new(9.0, 9.0).into()])).count().await?,
            1
        );

        // The column's own rules still hold, and a value of another kind is an error...
        let wrong = update!(place { outline: Some(square.with_srid(4326)) }).await.unwrap_err();
        assert!(wrong.to_string().contains("SRID"), "{wrong}");
        let line_as_point = db::table("places").select(["shape"]).value::<Point>("shape").await.unwrap_err();
        assert!(format!("{line_as_point:#}").contains("expected Point"), "{line_as_point:#}");
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn boxes_arrays_and_rasters_are_values() -> laravel::Result<()> {
    let app = support::app("laravel_postgis_values").await?;
    app.scope(async || {
        db::transaction(async |tx| {
            schema::create_raster_extension(tx).await?;
            schema::create_sfcgal_extension(tx).await?;
            tx.schema()
                .create("tiles", |table| {
                    table.id();
                    table.raw_column("tile", "raster").nullable();
                    table.raw_column("shapes", "geometry[]").nullable();
                    table.raw_column("odd\"name", "geometry").nullable();
                })
                .await?;
            schema::create_raster_index(tx, "tiles", "tile").await?;
            schema::create_nd_index(tx, "public.tiles", "odd\"name").await
        })
        .await?;

        let indexes: Vec<String> = db::query!(
            "select indexdef from pg_indexes where tablename = 'tiles' and indexdef like '%gist%' order by 1"
        )
        .select_as()
        .await?;
        assert!(indexes[0].contains("gist_geometry_ops_nd"), "{indexes:?}");
        assert!(indexes[1].contains("st_convexhull"), "{indexes:?}");

        let placement = Placement {
            upper_left_x: 0.0,
            upper_left_y: 2.0,
            scale_x: 1.0,
            scale_y: -1.0,
            skew_x: 0.0,
            skew_y: 0.0,
            srid: 28992,
        };
        let bands = [
            Pixels::Bit1(vec![0, 1, 1, 0]),
            Pixels::Bit2(vec![0, 1, 2, 3]),
            Pixels::Bit4(vec![0, 1, 2, 15]),
            Pixels::I8(vec![-128, 1, 2, 127]),
            Pixels::U8(vec![0, 1, 2, 255]),
            Pixels::I16(vec![i16::MIN, 1, 2, i16::MAX]),
            Pixels::U16(vec![0, 1, 2, u16::MAX]),
            Pixels::I32(vec![i32::MIN, 1, 2, i32::MAX]),
            Pixels::U32(vec![0, 1, 2, u32::MAX]),
            Pixels::F32(vec![-0.5, 1.0, 2.0, f32::MAX]),
            Pixels::F64(vec![-0.5, 1.0, 2.0, f64::MAX]),
        ];
        let bands = bands
            .map(|pixels| Band {
                nodata: Some(1.0),
                pixels,
            })
            .to_vec();
        let tile = Raster::new(2, 2, placement, bands)?;
        let shapes: GeometryArray = [Point::new(1.0, 2.0), Point::new(3.0, 4.0).with_srid(4326)]
            .into_iter()
            .collect();
        for (tile, shapes) in [
            (Some(&tile), Some(&shapes)),
            (None, None),
            (None, Some(&GeometryArray::default())),
        ] {
            db::table("tiles")
                .insert(db::values! { tile: tile, shapes: shapes })
                .await?;
        }

        let rows: Vec<(Option<Raster>, Option<GeometryArray>)> =
            db::query!("select st_asbinary(tile), shapes from tiles order by id")
                .select_as()
                .await?;
        assert_eq!(
            rows,
            [
                (Some(tile), Some(shapes)),
                (None, None),
                (None, Some(GeometryArray::default()))
            ]
        );

        let here = Point::new(1.5, 0.5).with_srid(28992);
        let with_data = db::table("tiles").filter(raster::intersects(col("tile"), here));
        assert_eq!(with_data.clone().count().await?, 1);
        let value = with_data.select([raster::band_value(col("tile"), 5, here).alias("value")]);
        assert_eq!(value.value::<f64>("value").await?, Some(255.0));

        let divided = raster::map_algebra(raster::band(col("tile"), 5), "[rast] / 5");
        let divided = db::table("tiles")
            .order_by("id")
            .select([raster::value(divided, here).alias("value")]);
        assert_eq!(divided.value::<f64>("value").await?, Some(51.0));

        let bounds = Bounds::new(0.0, 0.0, 5.0, 5.0);
        let inside = db::raw!(AssertSqlSafe(
            "(values ('POINT(1 1)'::geometry), ('POINT(9 9)'), ('POINT(4 4)')) t(g)"
        ));
        let points = db::table(inside);
        assert_eq!(
            points
                .clone()
                .filter(st::bbox_overlaps(col("g"), bounds))
                .count()
                .await?,
            2
        );
        let extent = points
            .select([st::extent(col("g")).alias("extent")])
            .value::<Bounds>("extent")
            .await?;
        assert_eq!(extent, Some(Bounds::new(1.0, 1.0, 9.0, 9.0)));
        let empty: Option<MultiPolygon> = db::query!("select null::geometry")
            .scalar::<Option<_>>()
            .await?
            .flatten();
        assert_eq!(empty, None);
        Ok(())
    })
    .await
}
