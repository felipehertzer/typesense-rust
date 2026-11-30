//! v31 `test/geo_filtering_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// v31 `GeoPolygonIndex` on its own.
#[derive(Default)]
struct GeoPolygonIndex(ts_index::geo::PolygonIndex);

impl GeoPolygonIndex {
    fn addPolygon(&mut self, coords: impl AsRef<[f64]>, seq_id: impl TryInto<u32>) -> Op<bool> {
        match self.0.add(coords.as_ref(), seq_id.try_into().unwrap_or(u32::MAX)) {
            Ok(()) => Op::ok_with(true),
            Err(e) => Op::err(400, e),
        }
    }
    fn removePolygon(&mut self, seq_id: impl TryInto<u32>) {
        self.0.remove(seq_id.try_into().unwrap_or(u32::MAX));
    }
    /// `findContainingPolygonsRecords(lat, lng[, &num_candidates])`.
    fn findContainingPolygonsRecords(&self, lat: f64, lng: f64) -> Vec<u32> {
        self.0.find(lat, lng).0
    }
    fn findContainingPolygonsRecords_n(&self, lat: f64, lng: f64, num_candidates: &mut usize) -> Vec<u32> {
        let (hits, n) = self.0.find(lat, lng);
        *num_candidates = n;
        hits
    }
}

/// The test's `geopolygon_box(lat, lng)`: a half-degree square.
fn geopolygon_box(lat: f64, lng: f64) -> Vec<f64> {
    vec![lat, lng, lat + 0.5, lng, lat + 0.5, lng + 0.5, lat, lng + 0.5]
}
