//! Reading and writing without a database.

use laravel_rust_postgis::raster::{Band, Pixels, Placement, Raster};
use laravel_rust_postgis::{
    Bounds, CompoundCurve, Coord, CurvePolygon, Dimensions, Geography, Geometry, GeometryCollection, GeometryKind,
    GeometryType, LineString, MultiPoint, Point, Polygon, PostgisError, Triangle,
};
use serde_json::json;

/// Every kind in every dimension it's written in here, and empty ones.
pub const EVERY_KIND: &[&str] = &[
    "POINT (1 2)",
    "POINT Z (1 2 3)",
    "POINT M (1 2 4)",
    "POINT ZM (1 2 3 4)",
    "LINESTRING (0 0, 1.5 -2.25)",
    "LINESTRING ZM (0 0 1 2, 1 1 3 4)",
    "POLYGON ((0 0, 4 0, 4 4, 0 0), (2 1, 3 1, 3 2, 2 1))",
    "MULTIPOINT ((0 0), (1 1))",
    "MULTILINESTRING ((0 0, 1 1), (2 2, 3 3))",
    "MULTIPOLYGON (((0 0, 1 0, 1 1, 0 0)), ((5 5, 6 5, 6 6, 5 5)))",
    "GEOMETRYCOLLECTION (POINT (0 0), LINESTRING (0 0, 1 1), GEOMETRYCOLLECTION (POINT (2 2)))",
    "GEOMETRYCOLLECTION Z (POINT Z (0 0 1), POLYGON Z ((0 0 0, 1 0 0, 1 1 0, 0 0 0)))",
    "CIRCULARSTRING (0 0, 1 1, 2 0)",
    "COMPOUNDCURVE (CIRCULARSTRING (0 0, 1 1, 2 0), (2 0, 3 0))",
    "CURVEPOLYGON (CIRCULARSTRING (0 0, 4 0, 4 4, 0 4, 0 0), (1 1, 3 3, 3 1, 1 1))",
    "CURVEPOLYGON (COMPOUNDCURVE (CIRCULARSTRING (0 0, 2 2, 4 0), (4 0, 0 0)))",
    "MULTICURVE ((0 0, 5 5), CIRCULARSTRING (4 0, 4 4, 8 4))",
    "MULTISURFACE (CURVEPOLYGON (CIRCULARSTRING (0 0, 4 0, 4 4, 0 4, 0 0)), ((10 10, 14 12, 11 10, 10 10)))",
    "POLYHEDRALSURFACE Z (((0 0 0, 0 0 1, 0 1 1, 0 0 0)), ((0 0 0, 0 1 0, 1 0 0, 0 0 0)))",
    "TIN Z (((0 0 0, 0 0 1, 0 1 0, 0 0 0)), ((0 0 0, 0 1 0, 1 1 0, 0 0 0)))",
    "TRIANGLE ((0 0, 0 9, 9 0, 0 0))",
    "POINT EMPTY",
    "LINESTRING EMPTY",
    "POLYGON EMPTY",
    "MULTIPOINT EMPTY",
    "GEOMETRYCOLLECTION EMPTY",
    "CURVEPOLYGON EMPTY",
    "TIN EMPTY",
];

#[test]
fn every_kind_survives_each_format() -> Result<(), PostgisError> {
    for text in EVERY_KIND {
        let geometry = Geometry::from_wkt(text)?.with_srid(28992);

        assert_eq!(geometry.to_wkt(), *text);
        assert_eq!(geometry.to_ewkt(), format!("SRID=28992;{text}"));
        assert_eq!(Geometry::from_wkt(&geometry.to_ewkt())?, geometry);
        assert_eq!(Geometry::from_ewkb(&geometry.to_ewkb())?, geometry, "{text}");
        assert_eq!(
            Geometry::from_ewkb(&geometry.to_wkb())?.with_srid(28992),
            geometry,
            "{text}"
        );
    }
    let kinds: std::collections::HashSet<_> = EVERY_KIND
        .iter()
        .map(|text| Geometry::from_wkt(text).unwrap().kind())
        .collect();
    assert_eq!(
        kinds.len(),
        GeometryKind::ALL.len(),
        "a kind is missing from `EVERY_KIND`"
    );
    Ok(())
}

#[test]
fn broken_input_is_an_error_and_never_a_panic() {
    for text in EVERY_KIND {
        let geometry = Geometry::from_wkt(text).unwrap().with_srid(4326);
        let (bytes, text) = (geometry.to_ewkb(), geometry.to_ewkt());
        for end in 0..bytes.len() {
            assert!(Geometry::from_ewkb(&bytes[..end]).is_err());
            let mut changed = bytes.clone();
            changed[end] ^= 0xFF;
            let _ = Geometry::from_ewkb(&changed);
        }
        for end in 0..text.len() {
            let _ = Geometry::from_wkt(&text[..end]);
        }
        assert!(Geometry::from_ewkb(&[bytes.as_slice(), &[0]].concat()).is_err());
        assert!(Geometry::from_wkt(&format!("{text})")).is_err());
    }

    // A count of four billion positions in a few bytes...
    assert!(Geometry::from_ewkb(&[1, 2, 0, 0, 0, 255, 255, 255, 255]).is_err());
    let deep = format!(
        "{}POINT (0 0){}",
        "GEOMETRYCOLLECTION (".repeat(10_000),
        ")".repeat(10_000)
    );
    assert!(
        Geometry::from_wkt(&deep)
            .unwrap_err()
            .to_string()
            .contains("nest too deep")
    );
    let deep_wkb = [1, 7, 0, 0, 0, 1, 0, 0, 0].repeat(10_000);
    assert!(
        Geometry::from_ewkb(&deep_wkb)
            .unwrap_err()
            .to_string()
            .contains("nest too deep")
    );
}

#[test]
fn extreme_numbers_stay_short_in_text() -> Result<(), PostgisError> {
    let point = Point::new(-1e308, 5e-324);

    assert_eq!(point.to_wkt(), "POINT (-1e308 5e-324)");
    assert_eq!(Point::from_wkt(&point.to_wkt())?, point);
    assert_eq!(
        Point::new(1e20, 0.000_001).to_wkt(),
        "POINT (100000000000000000000 0.000001)"
    );
    Ok(())
}

#[test]
fn text_is_read_in_every_common_spelling() -> Result<(), PostgisError> {
    let point = Point::from((1.0, 2.0, 3.0)).with_srid(4326);
    for text in [
        "SRID=4326;POINT Z (1 2 3)",
        "srid = 4326; pointz(1 2 3)",
        "SRID=4326;POINT(1 2 3)",
        "SRID=4326;Point Z(1e0 2.0 3)",
    ] {
        assert_eq!(Point::from_wkt(text)?, point, "{text}");
    }
    assert_eq!(
        MultiPoint::from_wkt("MULTIPOINT(0 0, 1 1)")?,
        MultiPoint::new([(0.0, 0.0), (1.0, 1.0)])?
    );
    assert_eq!(MultiPoint::from_wkt("MULTIPOINT((0 0), EMPTY)")?.parts().len(), 2);

    let error = |text| Geometry::from_wkt(text).unwrap_err().to_string();
    assert_eq!(error("POINT (1 x)"), "invalid WKT at byte 9: expected a number");
    assert_eq!(
        error("CIRCLE (1 1)"),
        "invalid WKT at byte 0: expected the name of a geometry"
    );
    assert_eq!(
        error("LINESTRING (0 0, 1 1 1)"),
        "a geometry can't mix XY and XYZ coordinates"
    );
    assert!(error("MULTIPOINT (LINESTRING (0 0, 1 1))").contains("can't hold it"));
    assert_eq!(
        Point::from_wkt("LINESTRING (0 0, 1 1)").unwrap_err().to_string(),
        "expected Point, but the geometry is a LineString"
    );
    Ok(())
}

#[test]
fn geometries_are_geojson_in_serde() -> Result<(), Box<dyn std::error::Error>> {
    let point = Point::lon_lat(4.9, 52.37);
    assert_eq!(
        serde_json::to_value(point)?,
        json!({ "type": "Point", "coordinates": [4.9, 52.37] })
    );
    assert_eq!(
        serde_json::to_value(Geography::new(point))?,
        serde_json::to_value(point)?
    );

    // Every coordinate system survives, and curves, which GeoJSON doesn't have...
    for text in EVERY_KIND
        .iter()
        .filter(|text| !text.contains('M') || text.starts_with("MULTI") || text.contains("GEOM"))
    {
        if ["TIN", "TRIANGLE", "POLYHEDRAL"]
            .iter()
            .any(|kind| text.starts_with(kind))
        {
            continue;
        }
        for srid in [0, 4326, 28992] {
            let geometry = Geometry::from_wkt(text)?.with_srid(srid);
            assert_eq!(
                serde_json::from_value::<Geometry>(serde_json::to_value(&geometry)?)?,
                geometry,
                "{text}"
            );
        }
    }
    assert!(
        Geometry::from_wkt("CIRCULARSTRING (0 0, 1 1, 2 0)")?
            .to_geojson()
            .is_err()
    );

    let read = |json| serde_json::from_value::<Geometry>(json).map_err(|error| error.to_string());
    assert_eq!(
        read(json!({ "type": "Point", "coordinates": [1, 2, 3, 4] }))?,
        Point::from((1.0, 2.0, 3.0)).with_srid(4326).into()
    );
    for json in [
        json!({ "type": "Point" }),
        json!({ "type": "Point", "coordinates": ["1", 2] }),
        json!({ "type": "Feature", "geometry": null }),
        json!({ "type": "LineString", "coordinates": [1, 2] }),
        json!(null),
        json!(5),
    ] {
        assert!(read(json.clone()).is_err(), "{json}");
    }
    Ok(())
}

#[test]
fn constructors_refuse_what_postgis_refuses() -> Result<(), PostgisError> {
    let flat = LineString::new([(0.0, 0.0), (1.0, 1.0)])?;
    let mixed = LineString::new([Coord::new(0.0, 0.0), Coord::new(1.0, 1.0).with_m(2.0)]);
    assert_eq!(
        mixed,
        Err(PostgisError::MixedDimensions(Dimensions::Xy, Dimensions::Xym))
    );

    let high = Geometry::from(Point::from((0.0, 0.0, 1.0)));
    assert!(GeometryCollection::new([flat.clone().into(), high]).is_err());
    let srids = [
        Point::new(0.0, 0.0).with_srid(4326),
        Point::new(1.0, 1.0).with_srid(28992),
    ];
    assert_eq!(MultiPoint::new(srids), Err(PostgisError::MixedSrids(4326, 28992)));

    // Parts take the SRID of the others, also when it changes later...
    let points = MultiPoint::new([Point::new(0.0, 0.0), Point::new(1.0, 1.0).with_srid(4326)])?;
    assert!(points.parts().iter().all(|point| point.srid() == 4326));
    assert!(points.with_srid(3857).into_iter().all(|point| point.srid() == 3857));

    assert!(
        Polygon::default()
            .with_hole([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 0.0)])
            .is_err()
    );
    assert_eq!(Triangle::new([(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)])?.ring().len(), 4);
    let back = LineString::new([(1.0, 1.0), (2.0, 0.0), (0.0, 0.0)])?;
    let curve = CompoundCurve::new([flat, back])?;
    assert_eq!(CurvePolygon::new([curve])?.kind(), GeometryKind::CurvePolygon);
    Ok(())
}

#[test]
fn constructors_check_the_shape() -> Result<(), PostgisError> {
    let line = |coords: [(f64, f64); 2]| LineString::new(coords).unwrap();
    let apart = CompoundCurve::new([line([(0.0, 0.0), (1.0, 1.0)]), line([(5.0, 5.0), (6.0, 6.0)])]);
    assert_eq!(
        apart.unwrap_err().to_string(),
        "invalid CompoundCurve: each part must start where the one before it ends"
    );
    assert!(CurvePolygon::new([LineString::new([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])?]).is_err());
    assert!(Polygon::new([(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 1.0, 0.0), (0.0, 0.0, 5.0)]).is_ok());

    let open = json!({ "type": "Polygon", "coordinates": [[[0, 0], [1, 0], [1, 1], [0, 1]]] });
    assert!(serde_json::from_value::<Polygon>(open).is_err());
    let odd = json!({ "type": "Point", "coordinates": [1, 2], "crs": { "properties": { "name": "EPSG:-5" } } });
    assert!(Point::from_geojson(&odd).is_err());
    assert_eq!(Point::new(1.0, f64::NAN).to_geojson(), Err(PostgisError::NotFinite));

    // An empty part takes the others' dimensions, so the binary form reads back the same...
    let points = MultiPoint::new([Point::empty(), Point::from((1.0, 2.0, 3.0))])?;
    assert_eq!(MultiPoint::from_ewkb(&points.to_ewkb())?, points);

    // PostGIS stores invalid shapes, so its binary form isn't checked...
    let single = [1, 2, 0, 0, 0, 1, 0, 0, 0]
        .into_iter()
        .chain([0; 16])
        .collect::<Vec<u8>>();
    assert_eq!(LineString::from_ewkb(&single)?.coords().len(), 1);

    let point: Point = "SRID=4326;POINT(4.9 52.37)".parse()?;
    assert_eq!(point.to_string(), "SRID=4326;POINT (4.9 52.37)");
    Ok(())
}

#[test]
fn rasters_only_take_values_that_their_pixels_hold() -> Result<(), PostgisError> {
    let placement = Placement {
        upper_left_x: 0.0,
        upper_left_y: 0.0,
        scale_x: 1.0,
        scale_y: -1.0,
        skew_x: 0.0,
        skew_y: 0.0,
        srid: 0,
    };
    let raster = |nodata, pixels| Raster::new(2, 1, placement, vec![Band { nodata, pixels }]);
    assert!(raster(None, Pixels::Bit1(vec![5, 1])).is_err());
    assert!(raster(None, Pixels::Bit4(vec![200, 1])).is_err());
    assert!(raster(Some(-9999.0), Pixels::U8(vec![0, 1])).is_err());
    assert!(raster(Some(f64::NAN), Pixels::I16(vec![0, 1])).is_err());
    assert!(raster(Some(0.5), Pixels::I32(vec![0, 1])).is_err());
    assert!(raster(Some(f64::MAX), Pixels::F32(vec![0.0, 1.0])).is_err());

    // -9999.9 isn't a 32-bit float, but the closest one still marks the cell...
    let float = raster(Some(-9999.9), Pixels::F32(vec![-9999.9, 1.0]))?;
    assert_eq!((float.value(0, 0, 0), float.value(0, 1, 0)), (None, Some(1.0)));
    assert_eq!(Raster::from_wkb(&float.to_wkb())?, float);
    let nan = raster(Some(f64::NAN), Pixels::F64(vec![f64::NAN, 1.0]))?;
    assert_eq!(nan.value(0, 0, 0), None);
    Ok(())
}

#[test]
fn bounds_cover_the_positions() -> Result<(), PostgisError> {
    let line = LineString::from_wkt("LINESTRING Z (0 5 1, 4 -1 3)")?;
    let bounds = line.bounds().unwrap();
    assert_eq!(bounds, Bounds::new(0.0, -1.0, 4.0, 5.0).with_z(1.0, 3.0));
    assert_eq!(
        (bounds.width(), bounds.height(), bounds.center()),
        (4.0, 6.0, Coord::new(2.0, 2.0))
    );
    assert_eq!(bounds.to_string().parse(), Ok(bounds));
    assert!(bounds.intersects(&Bounds::new(4.0, 5.0, 9.0, 9.0)) && !bounds.contains((5.0, 0.0)));
    assert_eq!(Point::empty().bounds(), None);
    for text in ["", "BOX(1 2)", "BOX(1 2,3 x)", "BOX3D(1 2,3 4)", "BOX(1 2,3 4"] {
        assert!(text.parse::<Bounds>().is_err(), "{text}");
    }
    Ok(())
}

#[cfg(feature = "geo-types")]
#[test]
fn geo_types_convert_both_ways() -> Result<(), PostgisError> {
    for text in EVERY_KIND
        .iter()
        .take(11)
        .filter(|text| !text.contains(" Z") && !text.contains(" M"))
    {
        let geometry = Geometry::from_wkt(text)?;
        let geo = geo_types::Geometry::try_from(geometry.clone())?;
        assert_eq!(Geometry::try_from(geo)?, geometry, "{text}");
    }
    let rect = geo_types::Rect::new((0.0, 0.0), (1.0, 2.0));
    assert_eq!(
        Geometry::try_from(geo_types::Geometry::from(rect))?.bounds(),
        Some(Bounds::new(0.0, 0.0, 1.0, 2.0))
    );
    assert!(geo_types::Point::try_from(Point::empty()).is_err());
    assert!(geo_types::Geometry::try_from(Geometry::from_wkt("CIRCULARSTRING (0 0, 1 1, 2 0)")?).is_err());
    Ok(())
}
