//! PostGIS's functions and operators for the query builder, and those that MySQL and MariaDB share.
//!
//! Each function's documentation shows its SQL on every database that has it. On the others, the
//! query returns an error instead of running.
//!
//! Each function is named after the one in PostGIS without its `ST_`, and takes model columns,
//! [`col`](laravel::db::col), geometries, numbers, other functions, and subqueries. A function
//! that answers yes or no returns a [`Condition`] for `filter`, `join`,
//! and `&`, `|`, and `!`. The others return an [`Expr`], which you can select,
//! compare, order by, and aggregate.
//!
//! ```
//! use laravel::db::{self, col};
//! use laravel_rust_spatial::{Distance, Geography, Point, st};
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

/// Declares functions that return an [`Expr`], or a [`Condition`] after `->`. The SQL is PostgreSQL's.
/// `on [mysql, mariadb]` uses it there too, and `, mysql = ".."` gives a database its own. On the
/// others, the query returns an error.
macro_rules! functions {
    ($(
        $(#[$doc:meta])+
        $name:ident($($argument:ident),*) $(-> $returns:ident)? = $sql:literal
            $(on [$($same:ident),+])? $(, $driver:ident = $own:literal)*;
    )+) => {
        $(
            $(#[$doc])+
            #[doc = ""]
            #[doc = concat!("PostgreSQL: `", $sql, "`")]
            $($(
                #[doc = ""]
                #[doc = concat!($crate::st::functions!(@name $same), ": the same")]
            )+)?
            $(
                #[doc = ""]
                #[doc = concat!($crate::st::functions!(@name $driver), ": `", $own, "`")]
            )*
            #[must_use]
            pub fn $name($($argument: impl Argument),*) -> $crate::st::functions!(@returns $($returns)?) {
                $(let $argument = $argument.into_argument();)*
                match $crate::driver::current() {
                    ::laravel::db::Driver::Postgres => db::raw!($sql).into(),
                    $($($crate::st::functions!(@driver $same) => db::raw!($sql).into(),)+)?
                    $($crate::st::functions!(@driver $driver) => db::raw!($own).into(),)*
                    other => $crate::driver::unsupported(stringify!($name), other).into(),
                }
            }
        )+

        #[cfg(test)]
        pub(crate) const TEMPLATES: &[$crate::st::Template] = &[$($crate::st::Template {
            name: stringify!($name),
            postgres: $sql,
            others: &[
                $($(($crate::st::functions!(@driver $same), $sql),)+)?
                $(($crate::st::functions!(@driver $driver), $own),)*
            ],
        }),+];
    };
    (@returns) => { Expr };
    (@returns $returns:ident) => { $returns };
    (@name mysql) => { "MySQL" };
    (@name mariadb) => { "MariaDB" };
    (@driver mysql) => { ::laravel::db::Driver::MySql };
    (@driver mariadb) => { ::laravel::db::Driver::MariaDb };
}
pub(crate) use functions;

/// The SQL of a function, for the tests.
#[cfg(test)]
pub(crate) struct Template {
    pub(crate) name: &'static str,
    pub(crate) postgres: &'static str,
    pub(crate) others: &'static [(db::Driver, &'static str)],
}

mod access;
mod aggregate;
mod argument;
mod construct;
#[cfg(test)]
mod database_tests;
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
/// use laravel_rust_spatial::{Geography, Point, st};
///
/// let here = st::value(Geography::new(Point::lon_lat(4.9, 52.37)));
/// let there = st::value(Geography::new(Point::lon_lat(4.91, 52.37)));
/// let meters = db::raw!("st_distance({here}, {there}, false)");
/// ```
#[must_use]
pub fn value(value: impl Argument) -> Expr {
    value.into_argument()
}
