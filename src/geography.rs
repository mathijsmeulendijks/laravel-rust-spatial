use std::borrow::Cow;
use std::ops::Deref;

use laravel::Result;
use laravel::db::{self, ColumnType, Driver, EncodedColumn, RawColumn};

use crate::column::{read, require_postgres, typed_name};
use crate::{Geometry, GeometryType};

/// The SRID that PostGIS gives a geography without one.
const WGS84: i32 = 4326;

/// A geometry on the earth's surface, which PostGIS stores in a `geography` column.
///
/// PostGIS measures between longitudes and latitudes in degrees for a `geometry`, and in meters
/// for a `geography`. The geometry's own methods work through `Deref`.
///
/// ```
/// use laravel_rust_postgis::{Geography, GeometryType, Point};
///
/// let amsterdam = Geography::new(Point::new(4.9, 52.37));
/// assert_eq!(amsterdam.srid(), 4326);
/// assert_eq!(amsterdam.x(), Some(4.9));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geography<T = Geometry>(T);

impl<T: GeometryType> Geography<T> {
    /// `geometry` as a geography, with SRID 4326 when it has none.
    #[must_use]
    pub fn new(geometry: T) -> Self {
        Self(if geometry.srid() == 0 {
            geometry.with_srid(WGS84)
        } else {
            geometry
        })
    }

    /// The geometry.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Deref for Geography<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: GeometryType> From<T> for Geography<T> {
    fn from(geometry: T) -> Self {
        Self::new(geometry)
    }
}

/// Stores the geometry in a `geography` column.
#[db::column_type]
impl<T: GeometryType> ColumnType for Geography<T> {
    fn sql_type(driver: Driver) -> Result<Cow<'static, str>> {
        require_postgres(driver)?;
        Ok(typed_name::<T>("geography"))
    }

    fn encode(&self, driver: Driver) -> Result<EncodedColumn> {
        require_postgres(driver)?;
        Ok(EncodedColumn::Binary(self.0.to_ewkb()))
    }

    fn decode(column: RawColumn<'_>) -> Result<Self> {
        read(&column).map(Self::new)
    }

    fn bind_sql(driver: Driver, parameter: &str) -> Result<String> {
        require_postgres(driver)?;
        Ok(format!("{parameter}::geography"))
    }
}
