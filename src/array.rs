use std::borrow::Cow;
use std::fmt::Write as _;

use laravel::Result;
use laravel::db::{self, ColumnType, Driver, EncodedColumn, RawColumn};

use crate::codec::wkb::Reader;
use crate::column::require_postgres;
use crate::{Geometry, GeometryType, PostgisError};

/// A `geometry[]`, such as the clusters that [`st::cluster_within`](crate::st::cluster_within)
/// returns.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GeometryArray(pub Vec<Geometry>);

impl<G: Into<Geometry>> FromIterator<G> for GeometryArray {
    fn from_iter<I: IntoIterator<Item = G>>(geometries: I) -> Self {
        Self(geometries.into_iter().map(Into::into).collect())
    }
}

#[db::column_type]
impl ColumnType for GeometryArray {
    fn sql_type(driver: Driver) -> Result<Cow<'static, str>> {
        require_postgres(driver)?;
        Ok("geometry[]".into())
    }

    fn encode(&self, driver: Driver) -> Result<EncodedColumn> {
        require_postgres(driver)?;
        let mut text = String::from("{");
        for (index, geometry) in self.0.iter().enumerate() {
            if index > 0 {
                // Geometries are the rare type whose arrays use a colon...
                text.push(':');
            }
            write_hex(&mut text, &geometry.to_ewkb());
        }
        text.push('}');
        Ok(EncodedColumn::Text(text))
    }

    fn decode(column: RawColumn<'_>) -> Result<Self> {
        if column.type_name() != "_geometry" {
            return Err(PostgisError::UnexpectedColumn(column.type_name().to_owned()).into());
        }
        let mut reader = Reader {
            bytes: column.bytes(),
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
                usize::try_from(reader.i32()?).map_err(|_| PostgisError::InvalidWkb("the array has a NULL"))?;
            let (geometry, rest) = reader
                .bytes
                .split_at_checked(length)
                .ok_or(PostgisError::InvalidWkb("it ends too early"))?;
            geometries.push(Geometry::from_ewkb(geometry)?);
            reader.bytes = rest;
        }
        Ok(Self(geometries))
    }
}

pub(crate) fn write_hex(text: &mut String, bytes: &[u8]) {
    for byte in bytes {
        let _ = write!(text, "{byte:02X}");
    }
}
