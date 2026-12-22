//! PostGIS's functions and operators for the query builder.
//!
//! Each function is named after the one in PostGIS without its `ST_`, and takes model columns,
//! [`col`](laravel::db::col), geometries, numbers, other functions, and subqueries. A function
//! that answers yes or no returns a [`Condition`] for `filter`, `join`,
//! and `&`, `|`, and `!`. The others return an [`Expr`], which you can select,
//! compare, order by, and aggregate.
//!
//! ```
//! use laravel::db::{self, col};
//! use laravel_rust_postgis::{Distance, Geography, Point, st};
//!
//! let here = Geography::new(Point::lon_lat(4.9, 52.37));
//!
//! let nearby = db::table("places")
//!     .filter(st::dwithin(col("position"), &here, Distance::kilometers(5.0)))
//!     .add_select([st::distance(col("position"), &here).alias("distance")])
//!     .order_by(st::knn(col("position"), &here));
//! ```
//!
//! For an argument that a function here leaves out, or a function of your own, use
//! [`db::raw!`](laravel::db::raw), with [`value`] around a geometry:
//!
//! ```
//! use laravel::db::{self, col};
//!
//! let route = col("route");
//! let svg = db::raw!("st_assvg({route}, 1, 3)");
//! ```

use laravel::db::{self, Condition, Expr};

/// Declares functions that return an [`Expr`], or a [`Condition`] after `->`.
macro_rules! functions {
    (@returns $returns:ty) => { $returns };
    (@returns) => { Expr };
    ($($(#[$doc:meta])* $name:ident($($argument:ident),*) $(-> $returns:ident)? = $sql:literal;)+) => {
        $(
            $(#[$doc])*
            #[doc = ""]
            #[doc = concat!("SQL: `", $sql, "`")]
            #[must_use]
            pub fn $name($($argument: impl Argument),*) -> functions!(@returns $($returns)?) {
                $(let $argument = $argument.into_argument();)*
                db::raw!($sql).into()
            }
        )+

        #[cfg(test)]
        pub(crate) const TEMPLATES: &[(&str, &str)] = &[$((stringify!($name), $sql)),+];
    };
}
pub(crate) use functions;

mod access;
mod aggregate;
mod argument;
mod construct;
mod export;
mod linear;
mod measurement;
mod predicate;
mod process;
pub mod sfcgal;
#[cfg(test)]
mod tests;
mod transform;

pub use access::*;
pub use aggregate::*;
pub use argument::Argument;
pub use construct::*;
pub use export::*;
pub use linear::*;
pub use measurement::*;
pub use predicate::*;
pub use process::*;
pub use transform::*;

/// A geometry with its type, to use in your own SQL:
///
/// ```
/// use laravel::db;
/// use laravel_rust_postgis::{Geography, Point, st};
///
/// let here = st::value(Geography::new(Point::lon_lat(4.9, 52.37)));
/// let there = st::value(Geography::new(Point::lon_lat(4.91, 52.37)));
/// let meters = db::raw!("st_distance({here}, {there}, false)");
/// ```
#[must_use]
pub fn value(value: impl Argument) -> Expr {
    value.into_argument()
}
