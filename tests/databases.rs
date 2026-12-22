//! The same application on every database: one migration, one model, and the same queries.

#![allow(missing_docs, reason = "models are public")]

mod support;

use laravel::config::database::ConnectionConfig;
use laravel::db::{self, Driver, col};
use laravel::model::{create, model, update};
use laravel_rust_spatial::schema::{self, Spatial, SpatialBlueprint};
use laravel_rust_spatial::{Distance, Geography, Geometry, GeometryType, LineString, Point, Polygon, st};

#[model]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub position: Geography<Point>,
    pub outline: Option<Polygon>,
    pub shape: Option<Geometry>,
}

async fn migrate(has_index: bool) -> laravel::Result<()> {
    db::transaction(async |tx| {
        schema::create_extension(tx).await?;
        tx.schema()
            .create("places", |table| {
                table.id();
                table.string("name");
                let position = table.spatial("position", Spatial::geography::<Point>().srid(4326));
                if has_index {
                    position.spatial_index();
                }
                table
                    .spatial("outline", Spatial::geometry::<Polygon>().srid(28992))
                    .nullable();
                table.spatial("shape", Spatial::geometry::<Geometry>()).nullable();
            })
            .await
    })
    .await
}

fn square(size: f64) -> Polygon {
    Polygon::new([(0.0, 0.0), (size, 0.0), (size, size), (0.0, size), (0.0, 0.0)])
        .unwrap()
        .with_srid(28992)
}

fn at(longitude: f64, latitude: f64) -> Geography<Point> {
    Geography::new(Point::lon_lat(longitude, latitude))
}

/// Models that store, find, change, and compare geometries.
async fn models() -> laravel::Result<()> {
    let mut office = create!(Place {
        name: "Office",
        position: at(4.9, 52.37),
        outline: Some(square(4.0)),
        shape: None,
    })
    .await?;
    create!(Place {
        name: "Berlin",
        position: at(13.4, 52.52),
        outline: None,
        shape: None
    })
    .await?;

    let line: Geometry = LineString::new([(0.0, 0.0), (1.0, 1.0)])?.into();
    update!(office {
        shape: Some(line.clone())
    })
    .await?;
    let found = Place::find(office.id).await?.unwrap();
    assert_eq!(
        (found.position, found.outline, found.shape),
        (at(4.9, 52.37), Some(square(4.0)), Some(line.clone()))
    );

    assert_eq!(
        Place::query()
            .filter(Place::position.eq(at(4.9, 52.37)))
            .count()
            .await?,
        1
    );
    assert_eq!(Place::query().filter(Place::shape.is_in([line])).count().await?, 1);
    assert_eq!(Place::query().filter(Place::outline.is_null()).count().await?, 1);
    Ok(())
}

/// Queries that measure, in the select list, a condition, an order, a join, and an aggregate.
async fn queries() -> laravel::Result<()> {
    let here = at(4.9, 52.37);
    let near = Place::query()
        .filter(st::dwithin_on_sphere(Place::position, here, Distance::kilometers(10.0)))
        .get()
        .await?;
    assert_eq!(
        near.iter().map(|place| place.name.as_str()).collect::<Vec<_>>(),
        ["Office"]
    );

    let distances: Vec<(String, f64)> = db::table("places")
        .order_by(st::distance_on_sphere(col("position"), here).desc())
        .select([
            col("name").into(),
            st::distance_on_sphere(col("position"), here).alias("distance"),
        ])
        .get()
        .await?;
    assert_eq!((distances[0].0.as_str(), distances[0].1.round()), ("Berlin", 576_004.0));
    assert_eq!(distances[1], ("Office".into(), 0.0));

    let inside = Point::new(1.0, 1.0).with_srid(28992);
    let joined: Vec<(String, f64)> = db::table("places as a")
        .join("places as b", st::contains(col("a.outline"), inside))
        .filter(col("b.name").eq("Berlin"))
        .select([col("a.name").into(), st::area(col("a.outline")).sum().alias("area")])
        .group_by(["a.name"])
        .get()
        .await?;
    assert_eq!(joined, [("Office".to_owned(), 16.0)]);

    let position: Option<Geography<Point>> = db::table("places").order_by("id").value("position").await?;
    assert_eq!(position, Some(here));
    Ok(())
}

async fn run(connection: ConnectionConfig, has_index: bool) -> laravel::Result<()> {
    let app = support::app_on([connection]);
    app.scope(async || {
        migrate(has_index).await?;
        models().await?;
        if has_index { queries().await } else { Ok(()) }
    })
    .await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn works_on_postgis() -> laravel::Result<()> {
    run(support::create(support::POSTGIS, "laravel_spatial_app").await?, true).await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_MYSQL_URL"]
async fn works_on_mysql() -> laravel::Result<()> {
    run(support::create(support::MYSQL, "laravel_spatial_app").await?, true).await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_MARIADB_URL"]
async fn works_on_mariadb() -> laravel::Result<()> {
    run(support::create(support::MARIADB, "laravel_spatial_app").await?, true).await
}

#[tokio::test]
async fn sqlite_stores_and_reads() -> laravel::Result<()> {
    run(ConnectionConfig::new("sqlite::memory:"), false).await?;
    let app = support::app_on([ConnectionConfig::new("sqlite::memory:")]);
    app.scope(async || {
        migrate(false).await?;
        // Every kind fits, also what MySQL has no room for...
        for wkt in ["POINT ZM (1 2 3 4)", "CIRCULARSTRING (0 0, 1 1, 2 0)", "POLYGON EMPTY"] {
            let shape = Geometry::from_wkt(wkt)?.with_srid(28992);
            let place = create!(Place {
                name: wkt,
                position: at(0.0, 0.0),
                outline: None,
                shape: Some(shape.clone())
            })
            .await?;
            assert_eq!(Place::find(place.id).await?.unwrap().shape, Some(shape));
        }
        let error = Place::query()
            .filter(st::intersects(Place::shape, Point::new(1.0, 1.0)))
            .get()
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("SQLite has no function for `intersects`"),
            "{error:#}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_MYSQL_URL"]
async fn mysql_refuses_what_it_cannot_store() -> laravel::Result<()> {
    let app = support::app_on([support::create(support::MYSQL, "laravel_spatial_refused").await?]);
    app.scope(async || {
        migrate(true).await?;
        for (wkt, reason) in [
            ("POINT Z (1 2 3)", "MySQL can't store Z coordinates and measures"),
            (
                "CIRCULARSTRING (0 0, 1 1, 2 0)",
                "MySQL can't store curves and surfaces",
            ),
        ] {
            let shape = Some(Geometry::from_wkt(wkt)?);
            let error = create!(Place {
                name: wkt,
                position: at(0.0, 0.0),
                outline: None,
                shape: shape
            })
            .await
            .unwrap_err();
            assert!(format!("{error:#}").contains(reason), "{error:#}");
        }
        assert_eq!(Place::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_MARIADB_URL"]
async fn mariadb_refuses_distances_that_it_gets_wrong() -> laravel::Result<()> {
    let app = support::app_on([support::create(support::MARIADB, "laravel_spatial_distance").await?]);
    app.scope(async || {
        migrate(true).await?;
        models().await?;
        let refused = async |distance: db::Expr| {
            let query = db::table("places").select([distance.alias("distance")]);
            format!("{:#}", query.value::<f64>("distance").await.unwrap_err())
        };
        let degrees = refused(st::distance(col("position"), at(0.0, 0.0))).await;
        assert!(degrees.contains("MariaDB would answer in degrees"), "{degrees}");
        let shapes = refused(st::distance(col("outline"), square(1.0))).await;
        assert!(
            shapes.contains("MariaDB only measures the distance between points"),
            "{shapes}"
        );

        let flat = st::distance(Point::new(0.0, 0.0), Point::new(3.0, 4.0));
        let query = db::table("places").select([flat.alias("distance")]);
        assert_eq!(query.value::<f64>("distance").await?, Some(5.0));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL and LARAVEL_TEST_MYSQL_URL"]
async fn a_second_database_of_another_kind_works_as_the_default() -> laravel::Result<()> {
    let app = support::app_on([
        support::create(support::POSTGIS, "laravel_spatial_second").await?,
        support::create(support::MYSQL, "laravel_spatial_second").await?,
    ]);
    app.scope(async || {
        for (connection, driver) in [("0", Driver::Postgres), ("1", Driver::MySql), ("0", Driver::Postgres)] {
            db::using_connection(connection, async {
                assert_eq!(db::default_connection()?.driver(), driver);
                if !db::default_connection()?.schema().has_table("places").await? {
                    migrate(true).await?;
                    models().await?;
                }
                queries().await
            })
            .await?;
        }
        Ok(())
    })
    .await
}
