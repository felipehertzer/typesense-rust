//! Geometry on the sphere as v31 does it with the S2 library: points from degrees (`S2LatLng::FromDegrees`
//! `ToPoint`), the haversine distance (`S2LatLng::GetDistance`, `GeoPoint::distance`), caps (`S2Cap`), loops
//! (`S2Loop`: point containment by edge crossings from `S2::Origin()`, normalization, validation) and the
//! orientation predicate (`s2pred::Sign`: a fast test, a stable one, then exact arithmetic with symbolic
//! perturbation), with v31's packing of a geopoint into an int64 (`GeoPoint::pack_lat_lng`).

use num_bigint::BigInt;
use num_traits::{Signed, Zero};

/// An `S2Point` (unit vector).
pub type P = [f64; 3];

/// `S1Angle::Degrees(d).radians()`.
pub fn radians(degrees: f64) -> f64 {
    (std::f64::consts::PI / 180.0) * degrees
}

/// `S2LatLng::FromDegrees(lat, lng).ToPoint()`.
pub fn from_degrees(lat: f64, lng: f64) -> P {
    let (phi, theta) = (radians(lat), radians(lng));
    let cosphi = phi.cos();
    [theta.cos() * cosphi, theta.sin() * cosphi, phi.sin()]
}

const MASK_H32_BITS: u64 = 0xFFFF_FFFF;

/// v31 `GeoPoint::pack_lat_lng`: micro-degrees (truncated) of each in 32 bits.
pub fn pack(lat: f64, lng: f64) -> i64 {
    let ilat = (lat * 1_000_000.0) as i32;
    let ilng = (lng * 1_000_000.0) as i32;
    (((ilat as u32 as u64) << 32) | (ilng as u32 as u64 & MASK_H32_BITS)) as i64
}

/// v31 `GeoPoint::unpack_lat_lng`: the degrees.
pub fn unpack(packed: i64) -> (f64, f64) {
    let p = packed as u64;
    let lat = f64::from(((p >> 32) & MASK_H32_BITS) as u32 as i32) / 1_000_000.0;
    let lng = f64::from((p & MASK_H32_BITS) as u32 as i32) / 1_000_000.0;
    (lat, lng)
}

/// `S2LatLng::GetDistance` (haversine) in radians, from degrees.
pub fn distance_radians(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (lat1, lat2, lng1, lng2) = (radians(a.0), radians(b.0), radians(a.1), radians(b.1));
    let dlat = (0.5 * (lat2 - lat1)).sin();
    let dlng = (0.5 * (lng2 - lng1)).sin();
    let x = dlat * dlat + dlng * dlng * lat1.cos() * lat2.cos();
    2.0 * x.min(1.0).sqrt().asin()
}

/// v31 `GeoPoint::distance` in meters (Earth radius 3958.75 miles × 1609 m).
pub fn distance_meters(a: (f64, f64), b: (f64, f64)) -> i64 {
    const EARTH_RADIUS: f64 = 3958.75;
    const METER_CONVERT: f64 = 1609.00;
    let dist = EARTH_RADIUS * distance_radians(a, b);
    (dist * METER_CONVERT) as i64
}

/// `S2Earth::MetersToRadians` / `RadiansToMeters`.
pub const EARTH_RADIUS_METERS: f64 = 6_371_010.0;

fn sub(a: &P, b: &P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: &P, b: &P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: &P, b: &P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm2(a: &P) -> f64 {
    a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}
fn neg(a: &P) -> P {
    [-a[0], -a[1], -a[2]]
}
fn normalize(a: &P) -> P {
    let n = norm2(a).sqrt();
    if n == 0.0 { *a } else { [a[0] * (1.0 / n), a[1] * (1.0 / n), a[2] * (1.0 / n)] }
}

/// v31 `GeoPolygonIndex::addPolygon`'s loop: `[lat, lng, lat, lng, …]` as an `S2Loop`, checked as an
/// `S2Polygon` (in the order given, as v31's messages number the edges) and normalized.
pub fn polygon_from_coords(coords: &[f64]) -> Result<Loop, String> {
    let pts: Vec<P> = coords.chunks(2).filter(|c| c.len() == 2).map(|c| from_degrees(c[0], c[1])).collect();
    let l = Loop::new(pts);
    if let Some(e) = l.polygon_validation_error() {
        return Err(e);
    }
    let mut l = l;
    l.normalize();
    Ok(l)
}

/// A polygon's latitude/longitude rectangle (degrees), for picking the candidates a point may be in; None
/// when the polygon holds a pole or spans half the longitudes (every point is a candidate).
#[derive(Debug, Clone, Copy)]
struct Rect {
    lat_lo: f64,
    lat_hi: f64,
    /// Longitudes from `lng_lo` eastward by `lng_span`.
    lng_lo: f64,
    lng_span: f64,
}

fn lat_lng_of(p: &P) -> (f64, f64) {
    (p[2].atan2((p[0] * p[0] + p[1] * p[1]).sqrt()).to_degrees(), p[1].atan2(p[0]).to_degrees())
}

impl Rect {
    fn of(l: &Loop) -> Option<Rect> {
        if l.vertices.len() < 3 || l.contains(&[0.0, 0.0, 1.0]) || l.contains(&[0.0, 0.0, -1.0]) {
            return None;
        }
        let ll: Vec<(f64, f64)> = l.vertices.iter().map(lat_lng_of).collect();
        let (mut lat_lo, mut lat_hi) = (f64::MAX, f64::MIN);
        for (lat, _) in &ll {
            lat_lo = lat_lo.min(*lat);
            lat_hi = lat_hi.max(*lat);
        }
        // An edge (a great-circle arc) can reach past its ends' latitudes.
        let n = l.vertices.len();
        for i in 0..n {
            let (a, b) = (l.vertex(i), l.vertex(i + 1));
            let nrm = cross(a, b);
            if norm2(&nrm) == 0.0 {
                continue;
            }
            for z in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
                let nn = normalize(&nrm);
                let d = dot(&z, &nn);
                let p = normalize(&[z[0] - d * nn[0], z[1] - d * nn[1], z[2] - d * nn[2]]);
                if dot(&cross(a, &p), &nrm) >= 0.0 && dot(&cross(&p, b), &nrm) >= 0.0 {
                    let (lat, _) = lat_lng_of(&p);
                    lat_lo = lat_lo.min(lat);
                    lat_hi = lat_hi.max(lat);
                }
            }
        }
        let mut lngs: Vec<f64> = ll.iter().map(|x| x.1).collect();
        lngs.sort_by(f64::total_cmp);
        let mut gap = (lngs[0] + 360.0 - lngs[lngs.len() - 1], lngs[0]);
        for w in lngs.windows(2) {
            if w[1] - w[0] > gap.0 {
                gap = (w[1] - w[0], w[1]);
            }
        }
        let lng_span = 360.0 - gap.0;
        if lng_span >= 180.0 {
            return None;
        }
        const EPS: f64 = 1e-9;
        Some(Rect { lat_lo: lat_lo - EPS, lat_hi: lat_hi + EPS, lng_lo: gap.1 - EPS, lng_span: lng_span + 2.0 * EPS })
    }

    fn contains(&self, lat: f64, lng: f64) -> bool {
        lat >= self.lat_lo && lat <= self.lat_hi && (lng - self.lng_lo).rem_euclid(360.0) <= self.lng_span
    }
}

/// v31 `GeoPolygonIndex`: each document's polygon; a point's search checks only the polygons whose
/// rectangle holds it (v31 #3056: its S2 terms shortlist the candidates), then each exactly.
#[derive(Debug, Clone, Default)]
pub struct PolygonIndex {
    polys: std::collections::HashMap<u32, (Vec<f64>, Loop, Option<Rect>)>,
}

impl PolygonIndex {
    /// v31 `addPolygon`: "Geopolygon for seq_id N is invalid: …" for a polygon that is not valid.
    pub fn add(&mut self, coords: &[f64], seq_id: u32) -> Result<(), String> {
        let l = polygon_from_coords(coords).map_err(|e| format!("Geopolygon for seq_id {seq_id} is invalid: {e}"))?;
        let rect = Rect::of(&l);
        self.polys.insert(seq_id, (coords.to_vec(), l, rect));
        Ok(())
    }

    pub fn remove(&mut self, seq_id: u32) {
        self.polys.remove(&seq_id);
    }

    /// v31 `findContainingPolygonsRecords`: the documents whose polygon holds the point, ascending, and how
    /// many polygons were candidates.
    pub fn find(&self, lat: f64, lng: f64) -> (Vec<u32>, usize) {
        let p = from_degrees(lat, lng);
        let mut candidates = 0;
        let mut out = Vec::new();
        for (seq, (_, l, rect)) in &self.polys {
            if rect.is_some_and(|r| !r.contains(lat, lng)) {
                continue;
            }
            candidates += 1;
            if l.contains(&p) {
                out.push(*seq);
            }
        }
        out.sort_unstable();
        (out, candidates)
    }

    /// Each document's coordinates, by sequence id.
    pub fn coords(&self) -> Vec<(u32, &[f64])> {
        let mut v: Vec<(u32, &[f64])> = self.polys.iter().map(|(s, (c, _, _))| (*s, c.as_slice())).collect();
        v.sort_by_key(|x| x.0);
        v
    }
}

/// The (lat, lng) pairs of a geopoint value: `[lat, lng]`, `[[lat, lng], …]`, or a nested field's flat
/// `[lat, lng, lat, lng, …]`.
pub fn value_points(v: &serde_json::Value) -> Vec<(f64, f64)> {
    let Some(a) = v.as_array() else { return Vec::new() };
    if a.first().is_some_and(serde_json::Value::is_number) {
        return a.chunks(2).filter(|c| c.len() == 2).filter_map(|c| Some((c[0].as_f64()?, c[1].as_f64()?))).collect();
    }
    a.iter()
        .filter_map(|p| p.as_array())
        .filter(|p| p.len() == 2)
        .filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?)))
        .collect()
}

/// The numeric index (`Index::num`) holding a geopoint field's cells (`cell`), as v31 keeps its points' S2 cell
/// ids in `geo_range_index` so that a radius or polygon filter reads the points near the region, not all of them.
pub const CELLS_SUFFIX: &str = "\u{1}cells";

/// The name of `field`'s cell index (`CELLS_SUFFIX`).
pub fn cells_field(field: &str) -> String {
    format!("{field}{CELLS_SUFFIX}")
}

/// Bits of each coordinate of a cell: 2^29 micro-degrees hold the 360° of longitude.
const CELL_BITS: u32 = 29;
const MICRO_LNG: i64 = 360_000_000;

/// A point's longitude in [0, 360°) and latitude in [0, 180°], in micro-degrees, as packed (`pack`): a longitude
/// past ±180° is the same meridian, a latitude past ±90° goes to the pole.
fn cell_xy(packed: i64) -> (u32, u32) {
    let p = packed as u64;
    let lat = i64::from(((p >> 32) & MASK_H32_BITS) as u32 as i32);
    let lng = i64::from((p & MASK_H32_BITS) as u32 as i32);
    ((lng + 180_000_000).rem_euclid(MICRO_LNG) as u32, (lat.clamp(-90_000_000, 90_000_000) + 90_000_000) as u32)
}

/// The bits of `v` at the even positions of the result.
fn spread(v: u32) -> u64 {
    let mut x = u64::from(v);
    x = (x | (x << 16)) & 0x0000_FFFF_0000_FFFF;
    x = (x | (x << 8)) & 0x00FF_00FF_00FF_00FF;
    x = (x | (x << 4)) & 0x0F0F_0F0F_0F0F_0F0F;
    x = (x | (x << 2)) & 0x3333_3333_3333_3333;
    (x | (x << 1)) & 0x5555_5555_5555_5555
}

/// A point's cell: its micro-degrees of longitude and latitude interleaved (a Z-order curve), so that every
/// square of the grid at every size is one range of cells (`cell_ranges`).
pub fn cell(packed: i64) -> i64 {
    let (x, y) = cell_xy(packed);
    (spread(x) | (spread(y) << 1)) as i64
}

/// A region's bounding box: a latitude range and a longitude (center, half width), degrees, the longitude unbounded
/// when None.
pub type GeoBox = ((f64, f64), Option<(f64, f64)>);

/// Squares of the grid each region is cut into, at most: a few range reads of the cell index, and the points read
/// outside the region (in the squares it crosses) about as many as those inside it.
const COVER_SQUARES: usize = 32;

/// The ranges of cells (`cell`) holding every point within the boxes (`ts_search` geo filter): each box cut into
/// squares of the grid, the squares inside it whole and those across its edges as small as `COVER_SQUARES` allows.
/// Sorted, apart.
pub fn cell_ranges(boxes: &[GeoBox]) -> Vec<(i64, i64)> {
    // Whole micro-degrees, one wider each way than the degrees: a point keeps its truncated micro-degrees.
    let micro =
        |d: f64, up: bool| -> i64 { if up { (d * 1e6).ceil() as i64 + 1 } else { (d * 1e6).floor() as i64 - 1 } };
    let mut ranges = Vec::new();
    for &((lat_lo, lat_hi), lng) in boxes {
        let y0 = (micro(lat_lo.clamp(-90.0, 90.0), false) + 90_000_000).clamp(0, 180_000_000) as u32;
        let y1 = (micro(lat_hi.clamp(-90.0, 90.0), true) + 90_000_000).clamp(0, 180_000_000) as u32;
        let full = (0, (MICRO_LNG - 1) as u32);
        let xs = match lng {
            Some((center, half)) if half < 180.0 => {
                let (lo, hi) = (micro(center - half, false), micro(center + half, true));
                if hi - lo + 1 >= MICRO_LNG {
                    vec![full]
                } else {
                    let (a, b) = (
                        (lo + 180_000_000).rem_euclid(MICRO_LNG) as u32,
                        (hi + 180_000_000).rem_euclid(MICRO_LNG) as u32,
                    );
                    if a <= b { vec![(a, b)] } else { vec![(a, full.1), (0, b)] }
                }
            }
            _ => vec![full],
        };
        for (x0, x1) in xs {
            cover_rect((x0, x1), (y0, y1), &mut ranges);
        }
    }
    ranges.sort_unstable();
    let mut out: Vec<(i64, i64)> = Vec::with_capacity(ranges.len());
    for (lo, hi) in ranges {
        match out.last_mut() {
            Some(last) if lo <= last.1.saturating_add(1) => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// Adds the cell ranges of the squares covering the rectangle `xs` × `ys` (inclusive): from the whole grid down,
/// each square across the rectangle's edge cut in four while the squares stay within `COVER_SQUARES`.
fn cover_rect(xs: (u32, u32), ys: (u32, u32), out: &mut Vec<(i64, i64)>) {
    // A square of size 2^s: its corner in units of its size.
    let mut inside: Vec<(u32, u32, u32)> = Vec::new();
    let mut across = vec![(CELL_BITS, 0u32, 0u32)];
    while let Some(&(s, _, _)) = across.first()
        && s > 0
    {
        let s = s - 1;
        let (mut new_inside, mut new_across) = (Vec::new(), Vec::new());
        for &(_, cx, cy) in &across {
            for (nx, ny) in [(cx * 2, cy * 2), (cx * 2 + 1, cy * 2), (cx * 2, cy * 2 + 1), (cx * 2 + 1, cy * 2 + 1)] {
                let (ax, bx) = (nx << s, ((nx + 1) << s) - 1);
                let (ay, by) = (ny << s, ((ny + 1) << s) - 1);
                if bx < xs.0 || ax > xs.1 || by < ys.0 || ay > ys.1 {
                    continue;
                }
                if ax >= xs.0 && bx <= xs.1 && ay >= ys.0 && by <= ys.1 {
                    new_inside.push((s, nx, ny));
                } else {
                    new_across.push((s, nx, ny));
                }
            }
        }
        if inside.len() + new_inside.len() + new_across.len() > COVER_SQUARES {
            break;
        }
        inside.extend(new_inside);
        across = new_across;
    }
    for (s, cx, cy) in inside.into_iter().chain(across) {
        let lo = spread(cx << s) | (spread(cy << s) << 1);
        out.push((lo as i64, (lo + (1u64 << (2 * s)) - 1) as i64));
    }
}

/// `S2Cap` with a center and a radius (as v31 makes them: a radius in radians).
#[derive(Debug, Clone, Copy)]
pub struct Cap {
    center: P,
    length2: f64,
}

impl Cap {
    pub fn new(center: P, radius_radians: f64) -> Self {
        let r = radius_radians.min(std::f64::consts::PI);
        let length2 = if r < 0.0 {
            -1.0
        } else {
            let length = 2.0 * (0.5 * r.min(std::f64::consts::PI)).sin();
            length * length
        };
        Cap { center, length2 }
    }

    /// `S2Cap::Contains(S2Point)`: the chord to the center within the radius's chord.
    pub fn contains(&self, p: &P) -> bool {
        norm2(&sub(&self.center, p)).min(4.0) <= self.length2
    }
}

/// `S2::Origin()`, written as S2 writes it (the same f64 values).
#[allow(clippy::excessive_precision)]
const ORIGIN: P = [-0.0099994664350250197, 0.0025924542609324121, 0.99994664350250195];

/// `S2::Ortho(a)`: a unit vector orthogonal to `a`.
fn ortho(a: &P) -> P {
    let abs = [a[0].abs(), a[1].abs(), a[2].abs()];
    let largest: i32 = if abs[0] > abs[1] {
        if abs[0] > abs[2] { 0 } else { 2 }
    } else if abs[1] > abs[2] {
        1
    } else {
        2
    };
    let mut k = largest - 1;
    if k < 0 {
        k = 2;
    }
    let mut temp = [0.012, 0.0053, 0.00457];
    temp[k as usize] = 1.0;
    normalize(&cross(a, &temp))
}

/// An exact value `mantissa × 2^exp` (S2's `ExactFloat` for the few products and sums `Sign` needs).
#[derive(Clone)]
struct Exact {
    m: BigInt,
    e: i32,
}

impl Exact {
    fn of(x: f64) -> Self {
        if x == 0.0 {
            return Exact { m: BigInt::zero(), e: 0 };
        }
        let bits = x.to_bits();
        let sign = if bits >> 63 == 1 { -1 } else { 1 };
        let exp = ((bits >> 52) & 0x7ff) as i32;
        let frac = bits & ((1u64 << 52) - 1);
        let (mant, e) = if exp == 0 { (frac, -1074) } else { (frac | (1u64 << 52), exp - 1075) };
        Exact { m: BigInt::from(mant) * sign, e }
    }
    fn mul(&self, o: &Exact) -> Exact {
        Exact { m: &self.m * &o.m, e: self.e + o.e }
    }
    fn add(&self, o: &Exact) -> Exact {
        if self.m.is_zero() {
            return o.clone();
        }
        if o.m.is_zero() {
            return self.clone();
        }
        let e = self.e.min(o.e);
        let a = &self.m << (self.e - e) as usize;
        let b = &o.m << (o.e - e) as usize;
        Exact { m: a + b, e }
    }
    fn sub(&self, o: &Exact) -> Exact {
        self.add(&Exact { m: -&o.m, e: o.e })
    }
    fn sgn(&self) -> i32 {
        if self.m.is_zero() {
            0
        } else if self.m.is_positive() {
            1
        } else {
            -1
        }
    }
}

type XP = [Exact; 3];

fn to_exact(p: &P) -> XP {
    [Exact::of(p[0]), Exact::of(p[1]), Exact::of(p[2])]
}

fn xcross(a: &XP, b: &XP) -> XP {
    [
        a[1].mul(&b[2]).sub(&a[2].mul(&b[1])),
        a[2].mul(&b[0]).sub(&a[0].mul(&b[2])),
        a[0].mul(&b[1]).sub(&a[1].mul(&b[0])),
    ]
}

fn xdot(a: &XP, b: &XP) -> Exact {
    a[0].mul(&b[0]).add(&a[1].mul(&b[1])).add(&a[2].mul(&b[2]))
}

/// `s2pred::SymbolicallyPerturbedSign` (points sorted lexicographically, a < b < c).
fn symbolically_perturbed_sign(a: &XP, b: &XP, c: &XP, b_cross_c: &XP) -> i32 {
    for s in [b_cross_c[2].sgn(), b_cross_c[1].sgn(), b_cross_c[0].sgn()] {
        if s != 0 {
            return s;
        }
    }
    let s = c[0].mul(&a[1]).sub(&c[1].mul(&a[0])).sgn();
    if s != 0 {
        return s;
    }
    if c[0].sgn() != 0 {
        return c[0].sgn();
    }
    if c[1].sgn() != 0 {
        return -c[1].sgn();
    }
    let s = c[2].mul(&a[0]).sub(&c[0].mul(&a[2])).sgn();
    if s != 0 {
        return s;
    }
    if c[2].sgn() != 0 {
        return c[2].sgn();
    }
    let s = a[0].mul(&b[1]).sub(&a[1].mul(&b[0])).sgn();
    if s != 0 {
        return s;
    }
    if b[0].sgn() != 0 {
        return -b[0].sgn();
    }
    if b[1].sgn() != 0 {
        return b[1].sgn();
    }
    if a[0].sgn() != 0 {
        return a[0].sgn();
    }
    1
}

fn lex_less(a: &P, b: &P) -> bool {
    a.partial_cmp(b) == Some(std::cmp::Ordering::Less)
}

/// `s2pred::ExactSign` with perturbation.
fn exact_sign(a: &P, b: &P, c: &P) -> i32 {
    let (mut pa, mut pb, mut pc) = (a, b, c);
    let mut perm = 1;
    if lex_less(pb, pa) {
        std::mem::swap(&mut pa, &mut pb);
        perm = -perm;
    }
    if lex_less(pc, pb) {
        std::mem::swap(&mut pb, &mut pc);
        perm = -perm;
    }
    if lex_less(pb, pa) {
        std::mem::swap(&mut pa, &mut pb);
        perm = -perm;
    }
    let (xa, xb, xc) = (to_exact(pa), to_exact(pb), to_exact(pc));
    let bxc = xcross(&xb, &xc);
    let mut s = xdot(&xa, &bxc).sgn();
    if s == 0 {
        s = symbolically_perturbed_sign(&xa, &xb, &xc, &bxc);
    }
    perm * s
}

/// `s2pred::StableSign`.
fn stable_sign(a: &P, b: &P, c: &P) -> i32 {
    let (ab, bc, ca) = (sub(b, a), sub(c, b), sub(a, c));
    let (ab2, bc2, ca2) = (norm2(&ab), norm2(&bc), norm2(&ca));
    const K: f64 = 3.2321 * f64::EPSILON;
    let (det, max_error) = if ab2 >= bc2 && ab2 >= ca2 {
        (-dot(&cross(&ca, &bc), c), K * (ca2 * bc2).sqrt())
    } else if bc2 >= ca2 {
        (-dot(&cross(&ab, &ca), a), K * (ab2 * ca2).sqrt())
    } else {
        (-dot(&cross(&bc, &ab), b), K * (bc2 * ab2).sqrt())
    };
    if det.abs() <= max_error {
        0
    } else if det > 0.0 {
        1
    } else {
        -1
    }
}

/// `s2pred::TriageSign`: the sign when the determinant is clear of its rounding error, else 0.
fn triage_sign(a: &P, b: &P, c: &P) -> i32 {
    const MAX_DET_ERROR: f64 = 1.8274 * f64::EPSILON;
    let det = dot(&cross(a, b), c);
    if det > MAX_DET_ERROR {
        1
    } else if det < -MAX_DET_ERROR {
        -1
    } else {
        0
    }
}

/// `s2pred::ExpensiveSign`: 0 when two points are equal, else the stable or the exact sign.
fn expensive_sign(a: &P, b: &P, c: &P) -> i32 {
    if a == b || b == c || c == a {
        return 0;
    }
    let s = stable_sign(a, b, c);
    if s != 0 {
        return s;
    }
    exact_sign(a, b, c)
}

/// `s2pred::Sign(a, b, c)`: +1 when a, b, c turn counter-clockwise, -1 clockwise, 0 only when two are equal.
pub fn sign(a: &P, b: &P, c: &P) -> i32 {
    match triage_sign(a, b, c) {
        0 => expensive_sign(a, b, c),
        s => s,
    }
}

/// `s2pred::OrderedCCW(a, b, c, o)`.
fn ordered_ccw(a: &P, b: &P, c: &P, o: &P) -> bool {
    let mut sum = 0;
    if sign(b, o, a) >= 0 {
        sum += 1;
    }
    if sign(c, o, b) >= 0 {
        sum += 1;
    }
    if sign(a, o, c) > 0 {
        sum += 1;
    }
    sum >= 2
}

/// `S2::CrossingSign(a, b, c, d)`: 1 when the edges cross at an interior point, 0 when they share a vertex
/// (or a vertex lies on the other edge), -1 otherwise.
/// (`S2EdgeCrosser::CrossingSign`: the fast opposite-orientation exit, the tangent test, then the signs.)
pub fn crossing_sign(a: &P, b: &P, c: &P, d: &P) -> i32 {
    let mut acb = -triage_sign(a, b, c);
    let mut bda = triage_sign(a, b, d);
    if acb == -bda && bda != 0 {
        return -1;
    }
    let norm = cross(&[b[0] + a[0], b[1] + a[1], b[2] + a[2]], &sub(b, a));
    let (a_tangent, b_tangent) = (cross(a, &norm), cross(&norm, b));
    let k = (1.5 + 1.0 / 3f64.sqrt()) * f64::EPSILON;
    if (dot(c, &a_tangent) > k && dot(d, &a_tangent) > k) || (dot(c, &b_tangent) > k && dot(d, &b_tangent) > k) {
        return -1;
    }
    if a == c || a == d || b == c || b == d {
        return 0;
    }
    if a == b || c == d {
        return -1;
    }
    if acb == 0 {
        acb = -expensive_sign(a, b, c);
    }
    if bda == 0 {
        bda = expensive_sign(a, b, d);
    }
    if bda != acb {
        return -1;
    }
    let cbd = -sign(c, d, b);
    if cbd != acb {
        return -1;
    }
    let dac = sign(c, d, a);
    if dac != acb { -1 } else { 1 }
}

/// `S2::VertexCrossing(a, b, c, d)`.
fn vertex_crossing(a: &P, b: &P, c: &P, d: &P) -> bool {
    if a == b || c == d {
        return false;
    }
    if a == d {
        return ordered_ccw(&ortho(a), c, b, a);
    }
    if b == c {
        return ordered_ccw(&ortho(b), d, a, b);
    }
    if a == c {
        return ordered_ccw(&ortho(a), d, b, a);
    }
    if b == d {
        return ordered_ccw(&ortho(b), c, a, b);
    }
    false
}

/// `S2::EdgeOrVertexCrossing(a, b, c, d)`.
fn edge_or_vertex_crossing(a: &P, b: &P, c: &P, d: &P) -> bool {
    match crossing_sign(a, b, c, d) {
        s if s < 0 => false,
        s if s > 0 => true,
        _ => vertex_crossing(a, b, c, d),
    }
}

/// `S2::AngleContainsVertex(a, b, c)`.
fn angle_contains_vertex(a: &P, b: &P, c: &P) -> bool {
    !ordered_ccw(&ortho(b), c, a, b)
}

/// `S2::TurnAngle(a, b, c)`.
fn turn_angle(a: &P, b: &P, c: &P) -> f64 {
    let (u, v) = (cross(a, b), cross(b, c));
    let angle = norm2(&cross(&u, &v)).sqrt().atan2(dot(&u, &v));
    if sign(a, b, c) > 0 { angle } else { -angle }
}

/// `S2Loop`.
#[derive(Debug, Clone)]
pub struct Loop {
    pub vertices: Vec<P>,
    origin_inside: bool,
}

impl Loop {
    /// `S2Loop(vertices)`: `origin_inside` set as `InitOriginAndBound` sets it.
    pub fn new(vertices: Vec<P>) -> Self {
        let mut l = Loop { vertices, origin_inside: false };
        let n = l.vertices.len();
        if n < 3 {
            // An empty or full loop: full when its vertex is in the southern hemisphere.
            l.origin_inside = n == 1 && l.vertices[0][2] < 0.0;
        } else {
            let v1_inside = angle_contains_vertex(&l.vertices[0], &l.vertices[1], &l.vertices[2]);
            if v1_inside != l.brute_force_contains(&l.vertices[1]) {
                l.origin_inside = true;
            }
        }
        l
    }

    fn vertex(&self, i: usize) -> &P {
        &self.vertices[i % self.vertices.len()]
    }

    fn brute_force_contains(&self, p: &P) -> bool {
        if self.vertices.len() < 3 {
            return self.origin_inside;
        }
        let mut inside = self.origin_inside;
        for i in 1..=self.vertices.len() {
            inside ^= edge_or_vertex_crossing(&ORIGIN, p, self.vertex(i - 1), self.vertex(i));
        }
        inside
    }

    /// `S2Loop::Contains(S2Point)`.
    pub fn contains(&self, p: &P) -> bool {
        self.brute_force_contains(p)
    }

    pub fn is_empty_or_full(&self) -> bool {
        self.vertices.len() == 1
    }

    pub fn is_empty(&self) -> bool {
        self.is_empty_or_full() && !self.origin_inside
    }

    /// `S2::GetCurvature` (degenerate vertices left in; v31 normalizes before it validates).
    fn curvature(&self) -> f64 {
        let n = self.vertices.len();
        let mut sum = 0.0;
        for i in 0..n {
            sum += turn_angle(self.vertex(i + n - 1), self.vertex(i), self.vertex(i + 1));
        }
        sum
    }

    /// The longitude span of the vertices, as the shortest arc that holds them all.
    fn lng_span(&self) -> f64 {
        let mut lngs: Vec<f64> = self.vertices.iter().map(|v| v[1].atan2(v[0])).collect();
        lngs.sort_by(f64::total_cmp);
        let n = lngs.len();
        if n < 2 {
            return 0.0;
        }
        let tau = 2.0 * std::f64::consts::PI;
        let mut max_gap = lngs[0] + tau - lngs[n - 1];
        for w in lngs.windows(2) {
            max_gap = max_gap.max(w[1] - w[0]);
        }
        tau - max_gap
    }

    /// `S2Loop::IsNormalized`: under half the sphere (a bound narrower than 180° of longitude, or a turning
    /// sum that is not negative).
    fn is_normalized(&self) -> bool {
        let pole_n = [0.0, 0.0, 1.0];
        let pole_s = [0.0, 0.0, -1.0];
        if !self.contains(&pole_n) && !self.contains(&pole_s) && self.lng_span() < std::f64::consts::PI {
            return true;
        }
        self.curvature() >= -3.42e-15 * self.vertices.len() as f64
    }

    /// `S2Loop::Normalize`: a loop over more than half the sphere is inverted (its vertices reversed).
    pub fn normalize(&mut self) {
        if !self.is_normalized() {
            self.vertices.reverse();
            self.origin_inside ^= true;
        }
    }

    /// `S2Loop::FindValidationError`: v31's texts ("Edge 2 has duplicate vertex with edge 4", ...).
    pub fn find_validation_error(&self) -> Option<String> {
        self.no_index_error().or_else(|| self.self_intersection())
    }

    /// `S2Polygon::FindValidationError` for a polygon of this one loop: the loop's own errors and an empty loop
    /// under `Loop 0: `, then the crossings.
    pub fn polygon_validation_error(&self) -> Option<String> {
        if let Some(e) = self.no_index_error() {
            return Some(format!("Loop 0: {e}"));
        }
        if self.is_empty() {
            return Some("Loop 0: empty loops are not allowed".into());
        }
        self.self_intersection()
    }

    /// `S2Loop::FindValidationErrorNoIndex`.
    fn no_index_error(&self) -> Option<String> {
        let n = self.vertices.len();
        if n < 3 {
            if self.is_empty_or_full() {
                return None;
            }
            return Some("Non-empty, non-full loops must have at least 3 vertices".into());
        }
        for i in 0..n {
            if self.vertex(i) == self.vertex(i + 1) {
                return Some(format!("Edge {i} is degenerate (duplicate vertex)"));
            }
            if *self.vertex(i) == neg(self.vertex(i + 1)) {
                return Some(format!("Vertices {} and {} are antipodal", i, (i + 1) % n));
            }
        }
        None
    }

    /// `s2shapeutil::FindSelfIntersection`: two edges that cross, or that end at the same vertex.
    fn self_intersection(&self) -> Option<String> {
        let n = self.vertices.len();
        if n < 3 {
            return None;
        }
        for i in 0..n {
            for j in i + 1..n {
                let (a0, a1) = (self.vertex(i), self.vertex(i + 1));
                let (b0, b1) = (self.vertex(j), self.vertex(j + 1));
                let s = crossing_sign(a0, a1, b0, b1);
                if s > 0 {
                    return Some(format!("Edge {i} crosses edge {j}"));
                }
                if s == 0 && a1 == b1 {
                    return Some(format!("Edge {i} has duplicate vertex with edge {j}"));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every point within a box (as the geo filter tests it) has its cell in the box's ranges, across the
    /// antimeridian and near the poles too, and the ranges stay few.
    #[test]
    fn cell_ranges_hold_every_point_of_the_box() {
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut rand = move |lo: f64, hi: f64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            lo + (seed >> 11) as f64 / (1u64 << 53) as f64 * (hi - lo)
        };
        let in_box = |b: &GeoBox, lat: f64, lng: f64| {
            lat >= b.0.0
                && lat <= b.0.1
                && b.1.is_none_or(|(center, half)| {
                    let d = (lng - center).abs() % 360.0;
                    d.min(360.0 - d) <= half
                })
        };
        for round in 0..400 {
            let (lat, deg) = (rand(-90.0, 90.0), if round % 4 == 0 { rand(0.0, 40.0) } else { rand(0.0, 0.5) });
            let lng = if round % 5 == 0 { None } else { Some((rand(-180.0, 180.0), rand(0.0, 3.0))) };
            let b = ((lat - deg, lat + deg), lng);
            let ranges = cell_ranges(&[b]);
            assert!(ranges.len() <= COVER_SQUARES * 2, "{} ranges", ranges.len());
            assert!(ranges.windows(2).all(|w| w[0].1 + 1 < w[1].0), "sorted and apart");
            for _ in 0..300 {
                let plat = lat + rand(-deg, deg) * 1.01;
                let plng = match lng {
                    Some((c, h)) => c + rand(-h, h) * 1.01,
                    None => rand(-180.0, 180.0),
                };
                let packed = pack(plat, plng);
                let (ulat, ulng) = unpack(packed);
                if !in_box(&b, ulat, ulng) {
                    continue;
                }
                let c = cell(packed);
                assert!(ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi), "{ulat},{ulng} in {b:?} outside its cells");
            }
        }
    }

    #[test]
    fn pack_round_trip_and_distance() {
        let p = pack(13.12631, 80.20252);
        let (lat, lng) = unpack(p);
        assert!((lat - 13.12631).abs() < 1e-6 && (lng - 80.20252).abs() < 1e-6);
        let d = distance_meters((48.85821, 2.294241), (48.8566, 2.3522));
        assert!((4200..4300).contains(&d), "{d}");
    }

    #[test]
    fn square_contains_its_center_whatever_the_order() {
        let pts = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)];
        for rev in [false, true] {
            let mut v: Vec<P> = pts.iter().map(|(a, b)| from_degrees(*a, *b)).collect();
            if rev {
                v.reverse();
            }
            let mut l = Loop::new(v);
            l.normalize();
            assert!(l.contains(&from_degrees(1.0, 1.0)), "rev {rev}");
            assert!(!l.contains(&from_degrees(3.0, 3.0)), "rev {rev}");
            assert!(l.find_validation_error().is_none());
        }
    }

    #[test]
    fn duplicate_vertex_reported_as_v31() {
        let pts = [(10.0, 20.0), (11.0, 12.0), (14.0, 16.0), (10.0, 20.0), (11.0, 40.0)];
        // v31 reports an invalid loop's edges in the order given (checked against rc25 with the vertices
        // reversed and rotated): the check runs before normalizing.
        let l = Loop::new(pts.iter().map(|(a, b)| from_degrees(*a, *b)).collect());
        assert_eq!(l.find_validation_error().as_deref(), Some("Edge 2 has duplicate vertex with edge 4"));
        let rev: Vec<P> = pts.iter().rev().map(|(a, b)| from_degrees(*a, *b)).collect();
        assert_eq!(Loop::new(rev).find_validation_error().as_deref(), Some("Edge 0 has duplicate vertex with edge 3"));
    }

    #[test]
    fn cap_contains_within_radius() {
        let c = Cap::new(from_degrees(0.0, 0.0), 1000.0 / EARTH_RADIUS_METERS);
        assert!(c.contains(&from_degrees(0.005, 0.0)));
        assert!(!c.contains(&from_degrees(0.02, 0.0)));
    }
}
