# Spatial data for Laravel Rust

Store points, lines, and areas in PostgreSQL with [PostGIS](https://postgis.net), MySQL, MariaDB, or SQLite, and query them with [Laravel Rust](https://github.com/laravel/rust-framework)'s models and query builder.

- [Installation](#installation)
- [Databases](#databases)
- [Migrations](#migrations)
- [Models](#models)
- [Queries](#queries)
- [Geometry types](#geometry-types)
- [Formats](#formats)
- [Distances and areas](#distances-and-areas)
- [Map tiles](#map-tiles)
- [Rasters](#rasters)
- [Compared with GeoDjango](#compared-with-geodjango)
- [Testing](#testing)

## Installation

This package needs a version of Laravel Rust that isn't released yet, because custom column types came after 0.5.0 ([laravel/rust-framework#1420](https://github.com/laravel/rust-framework/pull/1420)). Until the next release, use Laravel's development branch:

```toml
# Cargo.toml
[dependencies]
laravel-rust = { git = "https://github.com/laravel/rust-framework", branch = "0.x", features = ["database-postgres"] }
laravel-rust-spatial = { git = "https://github.com/mathijsmeulendijks/laravel-rust-spatial" }
```

For another database, use Laravel's `database-mysql` feature, which also covers MariaDB, or `database-sqlite`. There's no service provider to register. The package is tested with PostGIS 3.5, MySQL 8.4, and MariaDB 11.7; functions that need a recent version of PostGIS, GEOS, or SFCGAL say so in their documentation. The optional `geo-types` feature converts to and from the [`geo-types`](https://docs.rs/geo-types) crate, for calculations in Rust.

## Databases

The package follows the driver of your default connection, so the same migration, model, and query work on each of them:

| | PostGIS | MySQL | MariaDB | SQLite |
| --- | --- | --- | --- | --- |
| Points, lines, polygons, their multi kinds, and collections | Yes | Yes | Yes | Yes |
| Z coordinates, measures, curves, surfaces, and empty geometries | Yes | An error | An error | Yes |
| Rasters, `geometry[]`, and `box2d` | Yes | An error | An error | An error |
| Functions in `st` | All 345 | 69 | 56 | None |
| Spatial indexes | GiST, SP-GiST, and BRIN | Yes, on a column that isn't nullable | Yes, on a column that isn't nullable | An error |

The aim is that a function gives the same answer on every database that has it, or an error. The tests ask PostGIS, MySQL, and MariaDB the same questions and compare the answers. A query with a function that the database lacks returns an error such as "MariaDB has no function for `union`" without running.

These are the differences that remain:

- **Longitudes and latitudes on MySQL**: `distance`, `dwithin`, `length`, `area`, `intersects`, and `line_interpolate_point` treat SRID 4326 as PostGIS treats a `geography`: over the curve of the earth, and in meters. Use a `Geography` and both do the same, up to a few millionths. `contains`, `within`, and the other conditions use a flat plane, as PostGIS does. `envelope`, `centroid`, `convex_hull`, and `simplify` return MySQL's error that it doesn't have them for SRID 4326. Lines of more than 180 degrees, such as a box around the whole world, are an error too.
- **Longitudes and latitudes on MariaDB**: it only knows flat planes, so `distance`, `dwithin`, `length`, `area`, and `buffer` return an error for SRID 4326, and `intersects` uses straight lines. `distance_on_sphere` and `dwithin_on_sphere` measure in meters between points on every database but SQLite.
- **Wrong answers from MariaDB**: its distances are only right between points, it takes the end of a closed line for a boundary, and it sometimes loses parts in a union. The package returns an error there. A query that reaches such a row fails with `DOUBLE value is out of range`, followed by the reason.
- **Two coordinate systems on MariaDB**: it doesn't check a column's SRID. Comparing two different ones is an error, but with a spatial index the query can find no rows instead.
- **Indexes**: MySQL and MariaDB don't use one for `dwithin`, `dwithin_on_sphere`, and `knn`. On a big table, also filter with `st::bbox_overlaps`.
- **`Bounds`** has no SRID, which only PostGIS accepts next to a column that has one. Elsewhere, pass `st::set_srid(bounds, 4326)`.
- **Shapes**: a round corner has a different number of positions on each database, which makes the area of a buffer differ by up to about 1%. MariaDB's `envelope` of a point is a polygon without an area. `touches` and `crosses` can differ for a line that passes over itself.
- **SQLite** stores and reads geometries. It can't measure or compare them.

With a second connection to another kind of database, use `db::using_connection`, so that the package sees which one a query is for:

```rust
use laravel::db;
use laravel::model::model;
use laravel_rust_spatial::{Point, Polygon, st};

#[model]
pub struct Region {
    pub id: i64,
    pub area: Polygon,
}

async fn from_archive(here: Point) -> laravel::Result<Vec<Region>> {
    db::using_connection("archive", async {
        Region::query().filter(st::contains(Region::area, here)).get().await
    })
    .await
}
```

A query built outside it, or sent with `.on("archive")`, gets the SQL of the default connection.

## Migrations

Create the extension, which does nothing outside PostgreSQL, and add columns with `spatial`:

```rust
use laravel::db::Transaction;
use laravel_rust_spatial::schema::{self, SpatialBlueprint, Spatial};
use laravel_rust_spatial::{Point, Polygon};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    schema::create_extension(tx).await?;

    tx.schema()
        .create("places", |table| {
            table.id();
            table.string("name");
            table.spatial("position", Spatial::geography::<Point>().srid(4326)).spatial_index();
            table.spatial("outline", Spatial::geometry::<Polygon>().srid(28992)).nullable();
        })
        .await
}
```

Use a `geography` for longitudes and latitudes when you measure in meters, and a `geometry` for a flat coordinate system or when you need functions that only take geometries. The rest of this section is for PostGIS. `.z()` and `.m()` make a column take Z coordinates and measures. `spatial_index` adds a GiST index; `table.spatial_index_using("outline", SpatialIndex::SpGist)` adds an SP-GiST or BRIN one. `schema::create_nd_index(tx, "places", "outline")` adds one that also covers Z coordinates and measures.

## Models

A field has the type of its geometry. Wrap it in `Geography` for a `geography` column, and in `Option` for a nullable one:

```rust
use laravel::model::{create, model};
use laravel_rust_spatial::{Geography, Point, Polygon};

#[model]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub position: Geography<Point>,
    pub outline: Option<Polygon>,
}

async fn add_office() -> laravel::Result<Place> {
    create!(Place {
        name: "Office",
        position: Geography::new(Point::lon_lat(4.9, 52.37)),
        outline: None,
    })
    .await
}
```

Geometries serialize to GeoJSON, so a response or a page's props can go straight to a map.

## Queries

The [`st`](https://github.com/mathijsmeulendijks/laravel-rust-spatial/tree/main/src/st) module has PostGIS's functions without their `ST_`. They take model columns, `col`, geometries, other functions, and subqueries:

```rust
use laravel::db::{self, IntoExpr, col};
use laravel::model::model;
use laravel_rust_spatial::{Distance, Geography, Point, st};

#[model]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub position: Geography<Point>,
}

async fn nearby(here: Geography<Point>) -> laravel::Result<Vec<Place>> {
    Place::query()
        .filter(st::dwithin(Place::position, &here, Distance::kilometers(5.0)))
        .order_by(st::knn(Place::position, &here))
        .limit(10)
        .get()
        .await
}

async fn places_per_region() -> laravel::Result<Vec<(String, i64)>> {
    db::table("regions")
        .left_join("places", st::covers(col("regions.area"), col("places.position")))
        .group_by(["regions.name"])
        .select([col("regions.name").into(), col("places.id").count().alias("places")])
        .get()
        .await
}
```

A function that answers yes or no is a condition for `filter`, `having`, and joins, and combines with `&`, `|`, and `!`. The others are expressions: select them with `.alias("..")`, compare them with `.lt(..)`, order by them, or aggregate them.

- **Find rows with an index**: `dwithin`, `intersects`, `contains`, `covers`, `within`, and the bounding box operators such as `bbox_overlaps`. Order by `knn` instead of `distance` for the nearest rows.
- **Join the geometries of several rows**: `union_agg`, `collect_agg`, `make_line_agg`, and `extent`, with or without `group_by`.
- **Cluster rows**: `cluster_dbscan`, `cluster_kmeans`, and `cluster_within`.
- **Solids and advanced shapes**: `st::sfcgal`, which needs the `postgis_sfcgal` extension.

For an argument that a function leaves out, write the SQL with `db::raw!`. It takes columns and other functions as they are. Wrap a geometry in `st::value`, which tells PostgreSQL its type:

```rust
use laravel::db::{self, col};
use laravel_rust_spatial::{Geography, Point, st};

let outline = col("outline");
let smooth = db::raw!("st_buffer({outline}, 5, 'quad_segs=16 join=mitre')");

let here = st::value(Geography::new(Point::lon_lat(4.9, 52.37)));
let there = st::value(Geography::new(Point::lon_lat(13.4, 52.52)));
let meters = db::raw!("st_distance({here}, {there}, false)");
```

Without `st::value`, PostgreSQL has to guess the type. Next to a column it guesses right, but between two geographies it measures in degrees instead of meters.

A geometry from a polygon that crosses itself makes many functions fail. Check with `st::is_valid`, and repair with `st::make_valid`.

## Geometry types

| Type | PostGIS |
| --- | --- |
| `Point`, `LineString`, `Polygon` | The same |
| `MultiPoint`, `MultiLineString`, `MultiPolygon`, `GeometryCollection` | The same |
| `CircularString`, `CompoundCurve`, `CurvePolygon`, `MultiCurve`, `MultiSurface` | Curves |
| `PolyhedralSurface`, `Tin`, `Triangle` | Surfaces and solids |
| `Geometry` | Any of these, for a column or a function that returns several kinds |
| `Geography<T>` | A `geography` column of `T` |
| `GeometryArray` | `geometry[]`, such as clusters |
| `Bounds` | A `box2d`. Reads the box of `st::extent` |
| `Raster` | `raster` |

Each position may have a Z coordinate and a measure, and each geometry an SRID:

```rust
use laravel_rust_spatial::{Coord, GeometryType, LineString, Point, Polygon};

let point = Point::new(121_900.0, 487_200.0).with_srid(28992);
let track = LineString::new([Coord::new(0.0, 0.0).with_m(1.0), Coord::new(3.0, 4.0).with_m(2.0)])?;
let square = Polygon::new([(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (0.0, 0.0)])?;

assert_eq!(point.srid(), 28992);
assert_eq!(track.coords()[1].m, Some(2.0));
assert_eq!(square.bounds().unwrap().max_x, 4.0);
# Ok::<_, laravel_rust_spatial::SpatialError>(())
```

A constructor returns an error for a shape that PostGIS refuses, such as a ring that isn't closed, and so do the readers of text and GeoJSON. A geometry from the database or from binary isn't checked, because PostGIS also stores invalid ones.

## Formats

```rust
use laravel_rust_spatial::{Geometry, GeometryType};

let geometry = Geometry::from_wkt("SRID=4326;POINT (4.9 52.37)")?;

assert_eq!(geometry.to_ewkt(), "SRID=4326;POINT (4.9 52.37)");
assert_eq!(geometry.to_geojson()?["type"], "Point");
assert_eq!(Geometry::from_ewkb(&geometry.to_ewkb())?, geometry);
# Ok::<_, laravel_rust_spatial::SpatialError>(())
```

Reading untrusted input is safe: the sizes in it are checked before memory is reserved, and collections nest at most 32 levels.

GeoJSON is always in SRID 4326. For another coordinate system, the package writes the `crs` member that PostGIS also writes, so nothing is lost on the way back. GeoJSON has no curves and no measures: Serde writes a curve as well-known text, and leaves measures out. Transform to 4326 with `st::transform` for a map in the browser.

## Distances and areas

```rust
use laravel_rust_spatial::{Area, Distance};

let walk = Distance::miles(1.0) + Distance::meters(200.0);

assert_eq!(walk.as_kilometers(), 1.809344);
assert_eq!(Distance::meters(200.0) * Distance::meters(50.0), Area::hectares(1.0));
```

For another unit's square, use `Area::square(Distance::rods(1.0))`; dividing by it gives the number of them. Distances and areas bind as meters and square meters, and a selected `st::distance`, `st::length`, or `st::area` can be read into them. That's right for a `geography`, and for a `geometry` whose coordinate system uses meters.

## Map tiles

Tiles and rasters need PostGIS.

```rust
use laravel::db::{self, col};
use laravel_rust_spatial::st;

async fn tile(zoom: i32, x: i32, y: i32) -> laravel::Result<Option<Vec<u8>>> {
    let bounds = st::tile_envelope(zoom, x, y);
    let shape = st::transform(col("outline"), 3857);
    let rows = db::table("places")
        .filter(st::bbox_overlaps(col("outline"), st::transform(&bounds, 28992)))
        .select([col("name").into(), st::as_mvt_geom(shape, &bounds).alias("geom")]);

    db::table(db::raw!("{rows} as rows"))
        .select([st::as_mvt(db::raw!("rows"), "places", "geom").alias("tile")])
        .value("tile")
        .await
}
```

## Rasters

Create the extension with `schema::create_raster_extension(tx)`, the column with `table.raw_column("tile", "raster")`, and its index with `schema::create_raster_index(tx, "elevations", "tile")`. PostgreSQL can't send a raster as it is, so a query has to select it with `raster::as_wkb`, and a model can't have a raster field:

```rust
use laravel::db::{self, col};
use laravel_rust_spatial::{Point, Raster, raster};

async fn heights(here: Point) -> laravel::Result<Vec<(Raster, Option<f64>)>> {
    db::table("elevations")
        .filter(raster::intersects(col("tile"), here))
        .select([
            raster::as_wkb(col("tile")).alias("tile"),
            raster::value(col("tile"), here).alias("height"),
        ])
        .get()
        .await
}
```

## Compared with GeoDjango

| | GeoDjango | This package |
| --- | --- | --- |
| Points, lines, polygons, their multi kinds, and collections | Yes | Yes |
| Curves, surfaces, TINs, and triangles as column types | No | Yes |
| Z coordinates in columns | Yes | Yes |
| Measures in columns, with or without Z | No | Yes |
| `geography` columns | Yes | Yes |
| Rasters | Yes, through GDAL | Yes, without GDAL in the application |
| Spatial lookups | 34 | All of them, as functions for any part of a query |
| Database functions | 40 | Every function of PostGIS 3.5's `postgis` extension, some under one name for several spellings, and the common ones for rasters and SFCGAL |
| Clustering, coverages, linear referencing, and SFCGAL | No | Yes |
| Aggregates | Collect, extent, 3D extent, line, and union | Also polygonize, clusters, coverages, and tiles |
| Arrays of geometries | No | Yes |
| Spatial indexes | GiST, also on every dimension and on rasters | Also SP-GiST and BRIN |
| Distances and areas with units | Yes | Yes, with the same units |
| Form fields, map widgets, the admin, and importing files | Yes | No |
| MySQL, MariaDB, and SQLite | Yes, SQLite with SpatiaLite | Yes, SQLite only to store and read |
| Oracle | Yes | No |
| System libraries in the application | GEOS, PROJ, and GDAL | None |

GeoDjango also calculates in Python through GEOS. Here, calculate in the database, or in Rust with the `geo` crate through the `geo-types` feature.

## Testing

The tests need disposable servers on which they may create databases:

```shell
docker run --rm -d -p 5432:5432 -e POSTGRES_HOST_AUTH_METHOD=trust postgis/postgis:17-3.5
docker run --rm -d -p 3306:3306 -e MYSQL_ALLOW_EMPTY_PASSWORD=1 mysql:8.4
docker run --rm -d -p 3307:3306 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 mariadb:11.7

export LARAVEL_TEST_POSTGIS_URL=postgres://postgres@127.0.0.1:5432/postgres
export LARAVEL_TEST_MYSQL_URL=mysql://root@127.0.0.1:3306/mysql
export LARAVEL_TEST_MARIADB_URL=mariadb://root@127.0.0.1:3307/mysql
cargo test --all-features -- --include-ignored
```

One of them has PostgreSQL parse every function of this package, and fails when PostGIS has a function that the package lacks. Another fails when a function for MySQL or MariaDB isn't compared with PostGIS.

## License

The package is open-sourced software licensed under the [MIT license](LICENSE.md).
