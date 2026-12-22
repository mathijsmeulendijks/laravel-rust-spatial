use std::ops::Deref;

use crate::column::{column, read};
use crate::{Geometry, GeometryType, driver};

/// The SRID that PostGIS gives a geography without one.
const WGS84: i32 = 4326;

/// A geometry on the earth's surface, which PostGIS stores in a `geography` column.
///
/// PostGIS measures between longitudes and latitudes in degrees for a `geometry`, and in meters
/// for a `geography`. The geometry's own methods work through `Deref`.
///
/// ```
/// use laravel_rust_spatial::{Geography, GeometryType, Point};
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

column!(
    @[T: GeometryType] Geography<T>,
    value => "{value}::geography",
    |geography| driver::encode(&geography.0),
    |column| read(column).map(Self::new)
);
