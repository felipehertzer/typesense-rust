//! v31 `test/index_test.cpp`, ported (see `src/lib.rs`): v31's `GeoPoint` packing is `ts_index::geo`.

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_v31_tests::*;
#[test]
fn GeoPointPackUnpack() {
    let latlngs = [
        (43.677223, -79.630556),
        (-0.041935, 65.433296),    // Indian Ocean Equator
        (-66.035056, 173.187202),  // Newzealand
        (-65.015656, -158.336234), // Southern Ocean
        (84.552144, -159.742483),  // Arctic Ocean
        (84.517046, 171.730040),   // Siberian Sea
    ];
    for (lat, lng) in latlngs {
        let packed_latlng = ts_index::geo::pack(lat, lng);
        let (ulat, ulng) = ts_index::geo::unpack(packed_latlng);
        assert_float_eq(lat, ulat);
        assert_float_eq(lng, ulng);
    }
}
