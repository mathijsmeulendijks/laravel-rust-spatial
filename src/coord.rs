use std::fmt;

use crate::PostgisError;

/// The coordinates that each position of a geometry has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dimensions {
    /// X and Y.
    #[default]
    Xy,
    /// X, Y, and Z.
    Xyz,
    /// X, Y, and a measure.
    Xym,
    /// X, Y, Z, and a measure.
    Xyzm,
}

impl Dimensions {
    pub(crate) const fn new(z: bool, m: bool) -> Self {
        match (z, m) {
            (false, false) => Self::Xy,
            (true, false) => Self::Xyz,
            (false, true) => Self::Xym,
            (true, true) => Self::Xyzm,
        }
    }

    /// Whether positions have a Z coordinate.
    #[must_use]
    pub const fn has_z(self) -> bool {
        matches!(self, Self::Xyz | Self::Xyzm)
    }

    /// Whether positions have a measure.
    #[must_use]
    pub const fn has_m(self) -> bool {
        matches!(self, Self::Xym | Self::Xyzm)
    }

    /// The number of coordinates in each position.
    #[must_use]
    pub const fn count(self) -> usize {
        2 + self.has_z() as usize + self.has_m() as usize
    }

    /// What PostGIS writes after a type's name, such as the `ZM` of `PointZM`.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Xy => "",
            Self::Xyz => "Z",
            Self::Xym => "M",
            Self::Xyzm => "ZM",
        }
    }
}

impl fmt::Display for Dimensions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "XY{}", self.suffix())
    }
}

/// A position. For longitude and latitude, `x` is the longitude and `y` the latitude.
///
/// ```
/// use laravel_rust_postgis::Coord;
///
/// assert_eq!(Coord::from((4.9, 52.37)), Coord::new(4.9, 52.37));
/// assert_eq!(Coord::from((4.9, 52.37, 2.0)), Coord::new(4.9, 52.37).with_z(2.0));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Coord {
    /// The X coordinate, or longitude.
    pub x: f64,
    /// The Y coordinate, or latitude.
    pub y: f64,
    /// The Z coordinate, or elevation.
    pub z: Option<f64>,
    /// The measure.
    pub m: Option<f64>,
}

impl Coord {
    /// A position with X and Y.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y, z: None, m: None }
    }

    /// Set the Z coordinate.
    #[must_use]
    pub const fn with_z(self, z: f64) -> Self {
        Self { z: Some(z), ..self }
    }

    /// Set the measure.
    #[must_use]
    pub const fn with_m(self, m: f64) -> Self {
        Self { m: Some(m), ..self }
    }

    /// Which coordinates the position has.
    #[must_use]
    pub const fn dimensions(&self) -> Dimensions {
        Dimensions::new(self.z.is_some(), self.m.is_some())
    }

    /// The coordinates in the order X, Y, Z, M, without those the position lacks.
    pub(crate) fn ordinates(&self) -> impl Iterator<Item = f64> + use<> {
        [Some(self.x), Some(self.y), self.z, self.m].into_iter().flatten()
    }

    /// The position with `dimensions` coordinates, which `next` returns in the order X, Y, Z, M.
    pub(crate) fn read<E>(dimensions: Dimensions, mut next: impl FnMut() -> Result<f64, E>) -> Result<Self, E> {
        Ok(Self {
            x: next()?,
            y: next()?,
            z: dimensions.has_z().then(&mut next).transpose()?,
            m: dimensions.has_m().then(&mut next).transpose()?,
        })
    }
}

impl From<(f64, f64)> for Coord {
    fn from((x, y): (f64, f64)) -> Self {
        Self::new(x, y)
    }
}

impl From<(f64, f64, f64)> for Coord {
    fn from((x, y, z): (f64, f64, f64)) -> Self {
        Self::new(x, y).with_z(z)
    }
}

impl From<(f64, f64, f64, f64)> for Coord {
    fn from((x, y, z, m): (f64, f64, f64, f64)) -> Self {
        Self::new(x, y).with_z(z).with_m(m)
    }
}

impl From<[f64; 2]> for Coord {
    fn from([x, y]: [f64; 2]) -> Self {
        Self::new(x, y)
    }
}

impl From<[f64; 3]> for Coord {
    fn from([x, y, z]: [f64; 3]) -> Self {
        (x, y, z).into()
    }
}

/// The one set of dimensions that `all` have, or `Xy` when there are none.
pub(crate) fn shared_dimensions(all: impl IntoIterator<Item = Dimensions>) -> Result<Dimensions, PostgisError> {
    let mut all = all.into_iter();
    let Some(first) = all.next() else {
        return Ok(Dimensions::Xy);
    };
    match all.find(|other| *other != first) {
        Some(other) => Err(PostgisError::MixedDimensions(first, other)),
        None => Ok(first),
    }
}
