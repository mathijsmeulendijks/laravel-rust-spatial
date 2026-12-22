//! Distances and areas with a unit.
//!
//! ```
//! use laravel_rust_spatial::{Area, Distance};
//!
//! assert_eq!(Distance::kilometers(1.5).as_meters(), 1500.0);
//! assert_eq!(Distance::miles(1.0), Distance::meters(1609.344));
//! assert_eq!(Distance::kilometers(2.0) * Distance::meters(500.0), Area::hectares(100.0));
//! ```
//!
//! In a query they're a number of meters or square meters, which is what PostGIS measures in for a
//! `geography`, and for a `geometry` whose coordinate system uses meters.

use laravel::Result;
use laravel::db::{Decode, Row, Value};

macro_rules! measure {
    (
        $(#[$doc:meta])* $name:ident;
        $($(#[$unit_doc:meta])* $unit:ident, $as_unit:ident = $factor:expr;)+
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(f64);

        impl $name {
            $(
                $(#[$unit_doc])*
                #[must_use]
                pub const fn $unit(value: f64) -> Self {
                    Self(value * $factor)
                }

                #[doc = concat!("The number of ", stringify!($unit), ".")]
                #[must_use]
                pub const fn $as_unit(self) -> f64 {
                    self.0 / $factor
                }
            )+
        }

        impl std::ops::Add for $name {
            type Output = Self;

            fn add(self, other: Self) -> Self {
                Self(self.0 + other.0)
            }
        }

        impl std::ops::Sub for $name {
            type Output = Self;

            fn sub(self, other: Self) -> Self {
                Self(self.0 - other.0)
            }
        }

        impl std::ops::Mul<f64> for $name {
            type Output = Self;

            fn mul(self, factor: f64) -> Self {
                Self(self.0 * factor)
            }
        }

        impl std::ops::Div<f64> for $name {
            type Output = Self;

            fn div(self, divisor: f64) -> Self {
                Self(self.0 / divisor)
            }
        }

        impl std::iter::Sum for $name {
            fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
                all.fold(Self(0.0), std::ops::Add::add)
            }
        }

        impl From<$name> for Value<'_> {
            fn from(measure: $name) -> Self {
                measure.0.into()
            }
        }

        impl From<&$name> for Value<'_> {
            fn from(measure: &$name) -> Self {
                measure.0.into()
            }
        }

        impl Decode for $name {
            fn decode(row: &Row, index: usize) -> Result<Self> {
                f64::decode(row, index).map(Self)
            }
        }
    };
}

measure! {
    /// A distance, kept in meters.
    Distance;
    /// A distance in meters.
    meters, as_meters = 1.0;
    /// A distance in millimeters.
    millimeters, as_millimeters = 0.001;
    /// A distance in centimeters.
    centimeters, as_centimeters = 0.01;
    /// A distance in kilometers.
    kilometers, as_kilometers = 1000.0;
    /// A distance in inches.
    inches, as_inches = 0.0254;
    /// A distance in feet.
    feet, as_feet = 0.3048;
    /// A distance in US survey feet, which some American coordinate systems use.
    survey_feet, as_survey_feet = 1200.0 / 3937.0;
    /// A distance in yards.
    yards, as_yards = 0.9144;
    /// A distance in chains.
    chains, as_chains = 20.1168;
    /// A distance in furlongs.
    furlongs, as_furlongs = 201.168;
    /// A distance in miles.
    miles, as_miles = 1609.344;
    /// A distance in nautical miles.
    nautical_miles, as_nautical_miles = 1852.0;
    /// A distance in fathoms.
    fathoms, as_fathoms = 1.8288;
    /// A distance in micrometers.
    micrometers, as_micrometers = 0.000_001;
    /// A distance in links.
    links, as_links = 0.201_168;
    /// A distance in rods.
    rods, as_rods = 5.0292;
    /// A distance in British (Admiralty) nautical miles.
    uk_nautical_miles, as_uk_nautical_miles = 1853.184;
    /// A distance in German legal meters.
    german_meters, as_german_meters = 1.000_013_596_5;
    /// A distance in British feet (Sears 1922).
    british_feet, as_british_feet = 0.304_799_471_539;
    /// A distance in British yards (Sears 1922).
    british_yards, as_british_yards = 0.914_398_414_616;
    /// A distance in British chains (Benoit 1895 B).
    british_chains_benoit, as_british_chains_benoit = 20.116_782_494_4;
    /// A distance in British chains (Sears 1922).
    british_chains_sears, as_british_chains_sears = 20.116_765_121_6;
    /// A distance in British chains (Sears 1922 truncated).
    british_chains_sears_truncated, as_british_chains_sears_truncated = 20.116_756;
    /// A distance in chains (Benoit 1895 A).
    chains_benoit, as_chains_benoit = 20.116_782;
    /// A distance in chains (Sears).
    chains_sears, as_chains_sears = 20.116_764_5;
    /// A distance in links (Benoit 1895 A).
    links_benoit, as_links_benoit = 0.201_167_82;
    /// A distance in links (Sears).
    links_sears, as_links_sears = 0.201_167_65;
    /// A distance in Clarke's feet.
    clarke_feet, as_clarke_feet = 0.304_797_265_4;
    /// A distance in Clarke's links.
    clarke_links, as_clarke_links = 0.201_166_195_164;
    /// A distance in Gold Coast feet.
    gold_coast_feet, as_gold_coast_feet = 0.304_799_710_181_508;
    /// A distance in Indian yards.
    indian_yards, as_indian_yards = 0.914_398_530_744;
    /// A distance in Sears yards.
    sears_yards, as_sears_yards = 0.914_398_41;
}

measure! {
    /// An area, kept in square meters.
    Area;
    /// An area in square meters.
    square_meters, as_square_meters = 1.0;
    /// An area in square kilometers.
    square_kilometers, as_square_kilometers = 1_000_000.0;
    /// An area in hectares.
    hectares, as_hectares = 10_000.0;
    /// An area in ares.
    ares, as_ares = 100.0;
    /// An area in square feet.
    square_feet, as_square_feet = 0.3048 * 0.3048;
    /// An area in square yards.
    square_yards, as_square_yards = 0.9144 * 0.9144;
    /// An area in acres.
    acres, as_acres = 4_046.856_422_4;
    /// An area in square miles.
    square_miles, as_square_miles = 1609.344 * 1609.344;
}

impl Area {
    /// The area of a square with sides of this length, for a unit without its own constructor.
    ///
    /// ```
    /// use laravel_rust_spatial::{Area, Distance};
    ///
    /// let square_rod = Area::square(Distance::rods(1.0));
    ///
    /// assert_eq!((square_rod * 3.0) / square_rod, 3.0);
    /// ```
    #[must_use]
    pub const fn square(side: Distance) -> Self {
        Self(side.0 * side.0)
    }
}

impl std::ops::Mul for Distance {
    type Output = Area;

    fn mul(self, other: Self) -> Area {
        Area(self.0 * other.0)
    }
}

/// How many times one distance fits in another.
impl std::ops::Div for Distance {
    type Output = f64;

    fn div(self, unit: Self) -> f64 {
        self.0 / unit.0
    }
}

/// How many times one area fits in another.
impl std::ops::Div for Area {
    type Output = f64;

    fn div(self, unit: Self) -> f64 {
        self.0 / unit.0
    }
}

impl std::ops::Div<Distance> for Area {
    type Output = Distance;

    fn div(self, side: Distance) -> Distance {
        Distance(self.0 / side.0)
    }
}
