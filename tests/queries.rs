//! The functions in the query shapes where SQL that's put together tends to break: joins,
//! subqueries, unions, groups, window functions, and models with relations.

#![allow(missing_docs, reason = "models are public")]

mod support;

use laravel::db::schema::Blueprint;
use laravel::db::{self, col, exists, expr};
use laravel::model::{BelongsTo, HasMany, model};
use laravel_rust_spatial::{
    Bounds, Distance, Geography, Geometry, GeometryArray, GeometryType, LineString, Point, Polygon, st,
};

#[model]
pub struct City {
    pub id: i64,
    pub name: String,
    pub area: Polygon,
    #[has_many]
    pub shops: HasMany<Shop>,
}

#[model]
pub struct Shop {
    pub id: i64,
    pub city_id: Option<i64>,
    pub name: String,
    pub position: Option<Point>,
    #[belongs_to]
    pub city: BelongsTo<Option<City>>,
}

fn square(x: f64, y: f64, size: f64) -> Polygon {
    Polygon::new([(x, y), (x + size, y), (x + size, y + size), (x, y + size), (x, y)]).unwrap()
}

async fn seed() -> laravel::Result<()> {
    db::query!("create extension postgis").statement().await?;
    let schema = |table: &mut Blueprint| {
        table.id();
        table.string("name");
    };
    db::default_connection()?
        .schema()
        .create("cities", |table| {
            schema(table);
            table.raw_column("area", "geometry(Polygon)").spatial_index();
        })
        .await?;
    db::default_connection()?
        .schema()
        .create("shops", |table| {
            schema(table);
            table.foreign_id("city_id").nullable();
            table
                .raw_column("position", "geometry(Point)")
                .nullable()
                .spatial_index();
        })
        .await?;
    // East touches West along one side...
    db::table("cities")
        .insert([
            db::values! { name: "West", area: square(0.0, 0.0, 10.0) },
            db::values! { name: "East", area: square(10.0, 0.0, 10.0) },
            db::values! { name: "Far", area: square(100.0, 100.0, 10.0) },
        ])
        .await?;
    db::table("shops")
        .insert([
            db::values! { name: "Bakery", city_id: 1, position: Some(Point::new(1.0, 1.0)) },
            db::values! { name: "Bank", city_id: 1, position: Some(Point::new(4.0, 5.0)) },
            db::values! { name: "Cafe", city_id: 2, position: Some(Point::new(12.0, 1.0)) },
            db::values! { name: "Kiosk", city_id: None::<i64>, position: Some(Point::new(50.0, 50.0)) },
            db::values! { name: "Online", city_id: None::<i64>, position: None::<Point> },
        ])
        .await?;
    Ok(())
}

async fn joins_and_groups() -> laravel::Result<()> {
    // Join on where the shops are, with a bound value before and after the joined condition...
    let per_city = db::table("cities")
        .left_join("shops", st::contains(col("cities.area"), col("shops.position")))
        .filter(st::area(col("cities.area")).gt(50.0))
        .group_by(["cities.name"])
        .having(col("shops.id").count().ge(0_i64))
        .order_by(col("cities.name"))
        .select([
            col("cities.name").into(),
            col("shops.id").count().alias("shops"),
            st::collect_agg(col("shops.position")).alias("positions"),
        ]);
    let rows: Vec<(String, i64, Option<Geometry>)> = per_city.get().await?;
    let summary: Vec<_> = rows
        .iter()
        .map(|(name, shops, positions)| (name.as_str(), *shops, positions.as_ref().map(GeometryType::to_wkt)))
        .collect();
    assert_eq!(
        summary,
        [
            ("East", 1, Some("MULTIPOINT ((12 1))".into())),
            ("Far", 0, None),
            ("West", 2, Some("MULTIPOINT ((1 1), (4 5))".into())),
        ]
    );

    // A table joined to itself: every pair of cities that touch, once...
    let pairs: Vec<(String, String)> = db::table("cities as a")
        .join(
            "cities as b",
            st::touches(col("a.area"), col("b.area")) & col("a.id").lt(col("b.id")),
        )
        .select(["a.name", "b.name as other"])
        .get()
        .await?;
    assert_eq!(pairs, [("West".to_owned(), "East".to_owned())]);

    // One geometry from many, and a condition on it...
    let merged = db::table("cities").filter(col("id").le(2_i64)).select([
        st::union_agg(col("area")).alias("merged"),
        st::area(st::union_agg(col("area"))).alias("size"),
        st::extent(col("area")).alias("extent"),
    ]);
    let (outline, size, extent) = merged.first::<(Geometry, f64, Bounds)>().await?.unwrap();
    assert_eq!(
        (outline.bounds(), size, extent),
        (Some(extent), 200.0, Bounds::new(0.0, 0.0, 20.0, 10.0))
    );
    let wide = db::table("shops")
        .group_by(["city_id"])
        .having(st::length(st::make_line_agg(col("position"), col("id"))).gt(4.9))
        .select(["city_id"]);
    assert_eq!(wide.pluck::<Option<i64>>("city_id").await?, [Some(1)]);
    Ok(())
}

async fn subqueries_and_unions() -> laravel::Result<()> {
    let position = col("shops.position");

    // Correlated `exists`, negated, and a subquery as an argument...
    let in_a_city = db::table("cities").filter(st::contains(col("cities.area"), &position));
    let outside = db::table("shops").filter(!exists(in_a_city)).order_by("id");
    assert_eq!(outside.pluck::<String>("name").await?, ["Kiosk", "Online"]);

    let west = db::table("cities").filter(col("name").eq("West")).select(["area"]);
    let inside = db::table("shops").filter(st::within(&position, west.clone()) & col("name").ne("Bank"));
    assert_eq!(inside.pluck::<String>("name").await?, ["Bakery"]);
    let of_west = db::table("shops").filter(
        col("position").is_in(
            db::table("shops")
                .filter(st::within(col("position"), west))
                .select(["position"]),
        ),
    );
    assert_eq!(of_west.count().await?, 2);

    // A correlated scalar subquery in the select list: each shop's nearest city...
    let nearest = db::table("cities")
        .order_by(st::knn(col("cities.area"), &position))
        .limit(1)
        .select(["name"]);
    let rows: Vec<(String, Option<String>)> = db::table("shops")
        .filter(col("position").is_not_null())
        .order_by("id")
        .select([col("name").into(), expr(nearest).alias("city")])
        .get()
        .await?;
    let cities: Vec<_> = rows.iter().map(|(_, city)| city.as_deref().unwrap()).collect();
    assert_eq!(cities, ["West", "West", "East", "East"]);

    // A union whose members each bind a geometry, aggregated and paged from outside...
    let near = |x, y| {
        db::table("shops")
            .filter(st::dwithin(col("position"), Point::new(x, y), 5.0))
            .select(["name", "position"])
    };
    let both = db::union_all([near(1.0, 1.0), near(12.0, 1.0)]).order_by("name");
    assert_eq!(both.clone().pluck::<String>("name").await?, ["Bakery", "Bank", "Cafe"]);
    assert_eq!(both.count().await?, 3);
    let paged = near(1.0, 1.0).order_by(st::distance(col("position"), Point::new(4.0, 5.0)));
    assert_eq!(paged.select(["name"]).paginate::<String>(1).await?.items(), ["Bank"]);
    Ok(())
}

async fn windows_and_sets() -> laravel::Result<()> {
    let clusters: Vec<Option<i32>> = db::table("shops")
        .filter(col("position").is_not_null())
        .order_by("id")
        .select([st::cluster_dbscan(col("position"), 6.0, 2).alias("cluster")])
        .get()
        .await?;
    assert_eq!(clusters, [Some(0), Some(0), None, None]);
    let position = col("position");
    let ranks: Vec<(String, i64)> = db::table("shops")
        .filter(col("position").is_not_null())
        .select([col("name").into(), {
            let distance = st::distance(&position, Point::new(50.0, 50.0));
            db::raw!("rank() over (order by {distance})").alias("rank")
        }])
        .order_by("rank")
        .limit(2)
        .get()
        .await?;
    assert_eq!(ranks, [("Kiosk".to_owned(), 1), ("Cafe".to_owned(), 2)]);

    let groups: Vec<GeometryArray> = db::table("shops")
        .select([st::cluster_within(col("position"), 6.0).alias("groups")])
        .get()
        .await?;
    assert_eq!(groups[0].0.len(), 3);
    let corners = db::table("cities")
        .filter(col("id").eq(1_i64))
        .select([st::dump_points(col("area")).alias("corner")]);
    assert_eq!(corners.get::<Point>().await?.len(), 5);

    // A layer of a vector tile, from a subquery of rows...
    let tile = st::make_envelope(0.0, 0.0, 20.0, 20.0, 0);
    let rows = db::table("shops")
        .filter(st::bbox_overlaps(col("position"), &tile))
        .select([
            col("name").into(),
            st::as_mvt_geom(col("position"), &tile).alias("geom"),
        ]);
    let bytes: Option<Vec<u8>> = db::table(db::raw!("{rows} as rows"))
        .select([st::as_mvt(db::raw!("rows"), "shops", "geom").alias("mvt")])
        .value("mvt")
        .await?;
    assert!(bytes.unwrap().windows(6).any(|window| window == b"Bakery"));
    Ok(())
}

async fn models_and_relations() -> laravel::Result<()> {
    let far = square(100.0, 100.0, 10.0);

    // A relation with a spatial condition, and one that compares both sides...
    let here = Point::new(12.0, 1.0);
    let cities = City::query().has_where(City::shops, st::dwithin(Shop::position, here, 1.0));
    assert_eq!(cities.pluck(City::name).await?, ["East"]);
    let cities = City::query()
        .filter(st::disjoint(City::area, &far))
        .with(City::shops)
        .order_by(City::id)
        .get()
        .await?;
    assert_eq!(cities.iter().map(|city| city.shops.len()).collect::<Vec<_>>(), [2, 1]);

    let nearest = Shop::query()
        .filter(Shop::position.is_not_null())
        .order_by(st::knn(Shop::position, here))
        .with(Shop::city)
        .first()
        .await?
        .unwrap();
    assert_eq!(
        (nearest.name.as_str(), nearest.city.as_ref().unwrap().name.as_str()),
        ("Cafe", "East")
    );

    let furthest = Shop::query()
        .max::<f64>(st::distance(Shop::position, here))
        .await?
        .unwrap();
    assert!((furthest - 62.0).abs() < 1.0, "{furthest}");
    let limited = Shop::query()
        .order_by(Shop::id)
        .limit(2)
        .max::<f64>(st::x(Shop::position))
        .await?;
    assert_eq!(limited, Some(4.0));

    // Write what a function returns...
    db::table("cities")
        .filter(col("name").eq("Far"))
        .update(db::values! { area: st::envelope(st::buffer(&far, 5.0)) })
        .await?;
    let grown = City::query().filter(City::name.eq("Far")).first().await?.unwrap();
    assert_eq!(grown.area.bounds(), Some(Bounds::new(95.0, 95.0, 115.0, 115.0)));
    Ok(())
}

async fn geographies_measure_in_meters() -> laravel::Result<()> {
    let (amsterdam, berlin) = (
        Geography::new(Point::new(4.9041, 52.3676)),
        Geography::new(Point::new(13.4050, 52.5200)),
    );
    let from_dual = || db::table(db::raw!("(select 1) as t"));
    let distance: Option<Distance> = from_dual()
        .select([st::distance(amsterdam, berlin).alias("d")])
        .value("d")
        .await?;
    let kilometers = distance.unwrap().as_kilometers();
    assert!((570.0..585.0).contains(&kilometers), "{kilometers}");

    // In SQL of your own, `st::value` keeps the type that PostgreSQL would otherwise guess...
    let (from, to) = (st::value(amsterdam), st::value(berlin));
    let own: Option<Distance> = from_dual()
        .select([db::raw!("st_distance({from}, {to})").alias("d")])
        .value("d")
        .await?;
    assert_eq!(own, distance);

    assert!(
        from_dual()
            .filter(st::dwithin(amsterdam, berlin, Distance::kilometers(600.0)))
            .exists()
            .await?
    );
    assert!(
        !from_dual()
            .filter(st::dwithin(amsterdam, berlin, Distance::miles(300.0)))
            .exists()
            .await?
    );

    let route = Geography::new(LineString::new([(4.9041, 52.3676), (13.4050, 52.5200)])?);
    let row = from_dual()
        .select([
            st::length(&route).alias("length"),
            st::transform(st::geometry(amsterdam), 28992).alias("local"),
        ])
        .first::<(Distance, Point)>()
        .await?
        .unwrap();
    assert!((row.0.as_kilometers() - kilometers).abs() < 0.001);
    assert_eq!(row.1.srid(), 28992);
    assert!((row.1.x().unwrap() - 121_900.0).abs() < 200.0, "{:?}", row.1);
    Ok(())
}

#[tokio::test]
#[ignore = "requires LARAVEL_TEST_POSTGIS_URL"]
async fn functions_work_in_every_query_shape() -> laravel::Result<()> {
    let app = support::app("laravel_postgis_queries").await?;
    app.scope(async || {
        seed().await?;
        joins_and_groups().await?;
        subqueries_and_unions().await?;
        windows_and_sets().await?;
        models_and_relations().await?;
        geographies_measure_in_meters().await
    })
    .await
}
