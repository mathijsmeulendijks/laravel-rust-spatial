//! Migration helpers: typed columns, the PostGIS extensions, and a table's coordinate systems.

use std::fmt::Write as _;

use laravel::db::schema::{Blueprint, ColumnDefinition, IndexDefinition};
use laravel::db::{AssertSqlSafe, Driver, Transaction};

use crate::{Dimensions, GeometryType, driver};

/// A `geometry` or `geography` column that only takes some geometries.
///
/// ```
/// use laravel_rust_spatial::schema::Spatial;
/// use laravel_rust_spatial::{Geometry, Point, Polygon};
///
/// assert_eq!(Spatial::geometry::<Point>().srid(4326).to_string(), "geometry(Point, 4326)");
/// assert_eq!(Spatial::geography::<Polygon>().to_string(), "geography(Polygon)");
/// assert_eq!(Spatial::geometry::<Geometry>().z().srid(28992).to_string(), "geometry(GeometryZ, 28992)");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spatial {
    base: &'static str,
    kind: Option<&'static str>,
    dimensions: Dimensions,
    srid: Option<u32>,
}

impl Spatial {
    /// A column for geometries of type `T` on a flat plane.
    #[must_use]
    pub fn geometry<T: GeometryType>() -> Self {
        Self::of::<T>("geometry")
    }

    /// A column for geometries of type `T` on the earth's surface, which PostGIS measures in
    /// meters. Read and write it with a [`Geography<T>`](crate::Geography).
    #[must_use]
    pub fn geography<T: GeometryType>() -> Self {
        Self::of::<T>("geography")
    }

    fn of<T: GeometryType>(base: &'static str) -> Self {
        Self {
            base,
            kind: T::KIND.map(crate::GeometryKind::name),
            dimensions: Dimensions::Xy,
            srid: None,
        }
    }

    /// Only take geometries in this coordinate system, such as 4326 for GPS positions.
    #[must_use]
    pub const fn srid(self, srid: u32) -> Self {
        Self {
            srid: Some(srid),
            ..self
        }
    }

    /// The type in the SQL of `driver`. MySQL and MariaDB refuse PostgreSQL's type, which this keeps
    /// for Z coordinates and measures because they don't have them.
    fn sql(self, driver: Driver) -> String {
        let has_srid = match driver {
            Driver::Sqlite => return "blob".into(),
            Driver::MySql if self.dimensions == Dimensions::Xy => "srid ",
            Driver::MariaDb if self.dimensions == Dimensions::Xy => "ref_system_id=",
            _ => return self.to_string(),
        };
        let kind = self.kind.unwrap_or("geometry").to_lowercase();
        let srid = self.srid.or((self.base == "geography").then_some(4326));
        srid.map_or_else(|| kind.clone(), |srid| format!("{kind} {has_srid}{srid}"))
    }

    /// Only take geometries with a Z coordinate.
    #[must_use]
    pub const fn z(self) -> Self {
        Self {
            dimensions: Dimensions::new(true, self.dimensions.has_m()),
            ..self
        }
    }

    /// Only take geometries with a measure.
    #[must_use]
    pub const fn m(self) -> Self {
        Self {
            dimensions: Dimensions::new(self.dimensions.has_z(), true),
            ..self
        }
    }
}

/// The type in PostgreSQL's SQL.
impl std::fmt::Display for Spatial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.base)?;
        if self.kind.is_none() && self.srid.is_none() && self.dimensions == Dimensions::Xy {
            return Ok(());
        }
        write!(
            formatter,
            "({}{}",
            self.kind.unwrap_or("Geometry"),
            self.dimensions.suffix()
        )?;
        if let Some(srid) = self.srid {
            write!(formatter, ", {srid}")?;
        }
        formatter.write_char(')')
    }
}

/// How a spatial index is organized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpatialIndex {
    /// The usual choice, which also finds the nearest neighbors.
    Gist,
    /// Often faster than GiST for points and small shapes that barely overlap.
    SpGist,
    /// A tiny index for a huge table whose rows are stored roughly in spatial order.
    Brin,
}

/// Spatial columns and indexes for [`Blueprint`].
pub trait SpatialBlueprint {
    /// Add a spatial column.
    ///
    /// ```
    /// use laravel::db::Transaction;
    /// use laravel_rust_spatial::schema::{SpatialBlueprint, Spatial};
    /// use laravel_rust_spatial::{Point, schema};
    ///
    /// pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    ///     schema::create_extension(tx).await?;
    ///     tx.schema()
    ///         .create("places", |table| {
    ///             table.id();
    ///             table.string("name");
    ///             table.spatial("position", Spatial::geography::<Point>().srid(4326)).spatial_index();
    ///         })
    ///         .await
    /// }
    /// ```
    fn spatial(&mut self, name: &str, column: Spatial) -> &mut ColumnDefinition;

    /// Add a spatial index of another kind than `spatial_index`, which adds a GiST index.
    fn spatial_index_using(&mut self, column: &str, index: SpatialIndex) -> &mut IndexDefinition;
}

impl SpatialBlueprint for Blueprint {
    fn spatial(&mut self, name: &str, column: Spatial) -> &mut ColumnDefinition {
        self.raw_column(name, AssertSqlSafe(column.sql(driver::current())))
    }

    fn spatial_index_using(&mut self, column: &str, index: SpatialIndex) -> &mut IndexDefinition {
        self.index(column).algorithm(match index {
            SpatialIndex::Gist => "gist",
            SpatialIndex::SpGist => "spgist",
            SpatialIndex::Brin => "brin",
        })
    }
}

/// Add a GiST index on every dimension of a `geometry` column, for the operators that compare Z
/// and measures, such as [`st::bbox_overlaps_nd`](crate::st::bbox_overlaps_nd). It's called
/// `{table}_{column}_nd_index`.
///
/// # Errors
///
/// Returns an error when the table or the column doesn't exist, or the index already does.
pub async fn create_nd_index(tx: &mut Transaction<'_>, table: &str, column: &str) -> laravel::Result<()> {
    let expression = format!("{} gist_geometry_ops_nd", quoted(column));
    create_expression_index(tx, table, column, "nd", &expression).await
}

/// Add a GiST index on the outlines of a `raster` column, which the conditions in
/// [`raster`](crate::raster) use. It's called `{table}_{column}_raster_index`.
///
/// # Errors
///
/// Returns an error as [`create_nd_index`] does.
pub async fn create_raster_index(tx: &mut Transaction<'_>, table: &str, column: &str) -> laravel::Result<()> {
    let expression = format!("st_convexhull({})", quoted(column));
    create_expression_index(tx, table, column, "raster", &expression).await
}

async fn create_expression_index(
    tx: &mut Transaction<'_>,
    table: &str,
    column: &str,
    kind: &str,
    expression: &str,
) -> laravel::Result<()> {
    let name = quoted(&format!("{}_{column}_{kind}_index", table.replace('.', "_")));
    let table = table.split('.').map(quoted).collect::<Vec<_>>().join(".");
    tx.query(AssertSqlSafe(format!(
        "create index {name} on {table} using gist ({expression})"
    )))
    .statement()
    .await?;
    Ok(())
}

fn quoted(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

async fn create(tx: &mut Transaction<'_>, statement: &'static str) -> laravel::Result<()> {
    if tx.driver() != Driver::Postgres {
        return Ok(());
    }
    tx.query(statement).statement().await?;
    Ok(())
}

/// Create the `postgis` extension if the database doesn't have it. The database user needs the
/// right to create extensions. This does nothing on another database than PostgreSQL.
///
/// # Errors
///
/// Returns an error when the server doesn't have PostGIS or the user isn't allowed to create it.
pub async fn create_extension(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    create(tx, "create extension if not exists postgis").await
}

/// Create the `postgis_raster` extension, and `postgis` with it.
///
/// # Errors
///
/// Returns an error as [`create_extension`] does.
pub async fn create_raster_extension(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    create(tx, "create extension if not exists postgis_raster cascade").await
}

/// Create the `postgis_sfcgal` extension, which [`st::sfcgal`](crate::st::sfcgal) needs, and
/// `postgis` with it.
///
/// # Errors
///
/// Returns an error as [`create_extension`] does.
pub async fn create_sfcgal_extension(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    create(tx, "create extension if not exists postgis_sfcgal cascade").await
}
