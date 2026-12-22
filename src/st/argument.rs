use laravel::db::{Builder, Condition, Expr, IntoExpr, Raw};
use laravel::model::Column;

use crate::{Area, Distance};

/// What the functions of this package take: a column, a value, another function, raw SQL, or a
/// subquery.
///
/// A geometry of this package carries its type, as in `$1::geometry`. Without it, PostgreSQL has to
/// guess between functions with the same name, and measures two geographies in degrees. Give a
/// geometry its type in your own SQL with [`value`](super::value). Turn a value of another type
/// into an argument with [`db::expr`](laravel::db::expr).
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be an argument of a spatial function",
    note = "use a model's column, `col(..)`, a geometry, another function, or `db::expr(..)` for another value"
)]
pub trait Argument {
    /// The argument as an expression.
    fn into_argument(self) -> Expr;
}

macro_rules! arguments {
    ($([$($generic:ident),*] $type:ty),+ $(,)?) => { $(
        impl<$($generic),*> Argument for $type {
            fn into_argument(self) -> Expr {
                self.into_expr()
            }
        }
    )+ };
}

arguments!(
    [] Expr, [] &Expr,
    [] Raw, [] &Raw,
    [] Condition, [] &Condition,
    [M, T] Column<M, T>, [M, T] &Column<M, T>,
    [M] Builder<M>, [M] &Builder<M>,
    [] Distance, [] &Distance,
    [] Area, [] &Area,
    [] bool, [] i16, [] i32, [] i64, [] f32, [] f64,
    [] Option<f64>,
    [] &str, [] String, [] &String,
    [] Vec<u8>, [] &Vec<u8>, [] &[u8],
);
