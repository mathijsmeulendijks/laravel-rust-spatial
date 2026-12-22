use std::fmt;
use std::str::FromStr;

use crate::{Coord, Polygon, SpatialError};

/// A bounding box, such as the visible part of a map. It's PostGIS's `box2d`, or its `box3d` when
/// it has Z coordinates.
///
/// ```
/// use laravel_rust_spatial::Bounds;
///
/// let bounds = Bounds::new(3.3, 50.7, 7.2, 53.6);
/// assert!(bounds.contains((4.9, 52.37)));
/// assert_eq!("BOX(3.3 50.7,7.2 53.6)".parse(), Ok(bounds));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The lowest X coordinate.
    pub min_x: f64,
    /// The lowest Y coordinate.
    pub min_y: f64,
    /// The highest X coordinate.
    pub max_x: f64,
    /// The highest Y coordinate.
    pub max_y: f64,
    /// The lowest and the highest Z coordinate.
    pub z: Option<(f64, f64)>,
}

impl Bounds {
    /// The box between two corners.
    #[must_use]
    pub const fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
            z: None,
        }
    }

    /// Set the lowest and the highest Z coordinate.
    #[must_use]
    pub const fn with_z(self, min: f64, max: f64) -> Self {
        Self {
            z: Some((min, max)),
            ..self
        }
    }

    /// The width along the X axis.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }

    /// The height along the Y axis.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }

    /// The middle of the box, without a Z coordinate.
    #[must_use]
    pub fn center(&self) -> Coord {
        Coord::new(
            f64::midpoint(self.min_x, self.max_x),
            f64::midpoint(self.min_y, self.max_y),
        )
    }

    /// Whether `coord` is in the box or on its edge, by X and Y.
    #[must_use]
    pub fn contains(&self, coord: impl Into<Coord>) -> bool {
        let coord = coord.into();
        (self.min_x..=self.max_x).contains(&coord.x) && (self.min_y..=self.max_y).contains(&coord.y)
    }

    /// Whether the boxes share a position, by X and Y.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.min_x <= other.max_x && other.min_x <= self.max_x && self.min_y <= other.max_y && other.min_y <= self.max_y
    }

    /// The box as a polygon, without an SRID and Z coordinates.
    #[must_use]
    pub fn polygon(&self) -> Polygon {
        let Self {
            min_x,
            min_y,
            max_x,
            max_y,
            ..
        } = *self;
        let ring = [
            (min_x, min_y),
            (max_x, min_y),
            (max_x, max_y),
            (min_x, max_y),
            (min_x, min_y),
        ];
        Polygon::from_box(ring.map(Coord::from).to_vec())
    }

    pub(crate) fn extend(bounds: &mut Option<Self>, coord: &Coord) {
        let point = Self {
            min_x: coord.x,
            min_y: coord.y,
            max_x: coord.x,
            max_y: coord.y,
            z: coord.z.map(|z| (z, z)),
        };
        *bounds = Some(bounds.map_or(point, |known| Self {
            min_x: known.min_x.min(point.min_x),
            min_y: known.min_y.min(point.min_y),
            max_x: known.max_x.max(point.max_x),
            max_y: known.max_y.max(point.max_y),
            z: known.z.zip(coord.z).map(|((low, high), z)| (low.min(z), high.max(z))),
        }));
    }
}

/// Writes PostGIS's text form, such as `BOX(3.3 50.7,7.2 53.6)`.
impl fmt::Display for Bounds {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            min_x,
            min_y,
            max_x,
            max_y,
            z,
        } = self;
        match z {
            Some((low, high)) => write!(formatter, "BOX3D({min_x} {min_y} {low},{max_x} {max_y} {high})"),
            None => write!(formatter, "BOX({min_x} {min_y},{max_x} {max_y})"),
        }
    }
}

impl FromStr for Bounds {
    type Err = SpatialError;

    fn from_str(text: &str) -> Result<Self, SpatialError> {
        let (corners, count) = match text.strip_prefix("BOX3D(") {
            Some(rest) => (rest, 3),
            None => (text.strip_prefix("BOX(").ok_or(SpatialError::InvalidBox)?, 2),
        };
        let numbers: Vec<f64> = corners
            .strip_suffix(')')
            .ok_or(SpatialError::InvalidBox)?
            .split([',', ' '])
            .map(|number| number.parse().map_err(|_| SpatialError::InvalidBox))
            .collect::<Result<_, _>>()?;
        match (count, numbers.as_slice()) {
            (2, &[min_x, min_y, max_x, max_y]) => Ok(Self::new(min_x, min_y, max_x, max_y)),
            (3, &[min_x, min_y, low, max_x, max_y, high]) => {
                Ok(Self::new(min_x, min_y, max_x, max_y).with_z(low, high))
            }
            _ => Err(SpatialError::InvalidBox),
        }
    }
}
