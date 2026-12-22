use laravel::Result;
use laravel::db::RawColumn;

use crate::codec::wkb::Reader;
use crate::column::{column, hex};
use crate::{Geometry, GeometryType, SpatialError, driver};

/// A `geometry[]`, such as the clusters that [`st::cluster_within`](crate::st::cluster_within)
/// returns.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GeometryArray(pub Vec<Geometry>);

impl<G: Into<Geometry>> FromIterator<G> for GeometryArray {
    fn from_iter<I: IntoIterator<Item = G>>(geometries: I) -> Self {
        Self(geometries.into_iter().map(Into::into).collect())
    }
}

column!(
    GeometryArray,
    value => "{value}::geometry[]",
    |array| {
        driver::postgres_only("arrays of geometries", || {
            let geometries: Vec<String> = array.0.iter().map(|geometry| hex(&geometry.to_ewkb())).collect();
            // Geometries are the rare type whose arrays use a colon...
            format!("{{{}}}", geometries.join(":"))
        })
    },
    Self::read
);

impl GeometryArray {
    fn read(column: &RawColumn<'_>) -> Result<Self> {
        if column.type_name != "_geometry" {
            return Err(SpatialError::UnexpectedColumn(column.type_name.to_owned()).into());
        }
        let mut reader = Reader {
            bytes: column.bytes,
            little: false,
        };
        let dimensions = reader.i32()?;
        let (_has_nulls, _element_type) = (reader.i32()?, reader.u32()?);
        let mut count: i64 = i64::from(dimensions > 0);
        for _ in 0..dimensions {
            count = count.saturating_mul(reader.i32()?.into());
            let _lower_bound = reader.i32()?;
        }

        let mut geometries = Vec::new();
        for _ in 0..count {
            let length =
                usize::try_from(reader.i32()?).map_err(|_| SpatialError::InvalidWkb("the array has a NULL"))?;
            let (geometry, rest) = reader
                .bytes
                .split_at_checked(length)
                .ok_or(SpatialError::InvalidWkb("it ends too early"))?;
            geometries.push(Geometry::from_ewkb(geometry)?);
            reader.bytes = rest;
        }
        Ok(Self(geometries))
    }
}
