//! Geopoint and geopolygon filter values, v31 src/filter.cpp:78-328 and the geo branch of `toFilter` (:664).

use super::cstr::{at, find_byte, is_float, split, stof, trim_bytes};
use super::{
    DEFAULT_EXACT_GEO_FILTER_RADIUS_VALUE, EXACT_GEO_FILTER_RADIUS_KEY, Filter, GEO_FILTER_RADIUS_KEY, NumComparator,
};
use serde_json::json;
use ts_schema::{ApiError, ApiResult, Field};

const UNIT_ERROR: &str = "Unit must be either `km` or `mi`.";

/// The geo branch of `toFilter` (src/filter.cpp:664).
pub(crate) fn geo_filter(field: &Field, field_name: &str, raw: &str) -> ApiResult<Filter> {
    let mut filter = Filter { field_name: field_name.to_string(), ..Default::default() };
    let b = raw.as_bytes();
    let brackets = b.iter().filter(|&&c| c == b'[').count();
    if (at(b, 0) == b'(' && brackets > 0) || brackets > 1 || raw.contains(':') {
        let msg = format!(
            "Value of filter field `{}`: must be in the `([-44.50, 170.29], radius: 0.75 km, exact_filter_radius: 5 km)` or \
             ([56.33, -65.97, 23.82, -127.82], exact_filter_radius: 7 km) format.",
            field.name
        );
        parse_geopoint_filter_value(raw, &msg, &mut filter)?;
        return Ok(filter);
    }

    let msg = format!(
        "Value of filter field `{}`: must be in the `(-44.50, 170.29, 0.75 km)` or (56.33, -65.97, 23.82, -127.82) format.",
        field.name
    );
    if at(b, 0) == b'[' && raw.ends_with(']') {
        // Splitting on "),"" leaves the last value with its own ')' and gets one more appended (src/filter.cpp:686).
        for mut value in split(&raw[1..raw.len() - 1], "),") {
            value.push(')');
            let processed = parse_old_geopoint_filter_value(&value, &msg, field.is_geopolygon())?;
            filter.values.push(processed);
            filter.comparators.push(NumComparator::LessThanEquals);
        }
    } else {
        let processed = parse_old_geopoint_filter_value(raw, &msg, field.is_geopolygon())?;
        filter.values.push(processed);
        filter.comparators.push(NumComparator::LessThanEquals);
    }
    Ok(filter)
}

/// The `(lat, lng, 2 km)` / `(lat, lng, lat, lng, ...)` format (src/filter.cpp:78).
fn parse_old_geopoint_filter_value(raw: &str, msg: &str, is_geopolygon: bool) -> ApiResult<String> {
    let b = raw.as_bytes();
    if !(at(b, 0) == b'(' && b.last() == Some(&b')')) {
        return Err(ApiError::bad_request(msg));
    }
    let inner = &raw[1..raw.len() - 1];
    let values = split(inner, ",");
    if values.len() < 3 && !is_geopolygon {
        return Err(ApiError::bad_request(msg));
    }
    if is_geopolygon && values.len() != 2 {
        return Err(ApiError::bad_request("Value of geopolygon filter field must be in the format `(-44.50, 170.29)`"));
    }
    let num_floats = values.iter().filter(|v| is_float(v)).count();
    let is_polygon = num_floats == values.len();
    if !is_polygon {
        if !is_float(&values[0]) || !is_float(&values[1]) {
            return Err(ApiError::bad_request(msg));
        }
        // Only these two spellings; `NAN` passes (src/filter.cpp:120).
        if ["nan", "NaN"].contains(&values[0].as_str()) || ["nan", "NaN"].contains(&values[1].as_str()) {
            return Err(ApiError::bad_request(msg));
        }
    }
    if is_polygon {
        return Ok(inner.to_string());
    }
    let distance = &values[2];
    let (dist, unit) = distance_and_unit(distance, msg)?;
    Ok(format!("{}, {}, {}, {}", values[0], values[1], dist, unit))
}

/// `validate_geofilter_distance` (src/filter.cpp:159), also inlined in the old format: the unit is the last two
/// bytes, and the number is what is left after splitting on the unit.
fn distance_and_unit(raw: &str, msg: &str) -> ApiResult<(String, &'static str)> {
    let b = raw.as_bytes();
    if b.len() < 2 {
        return Err(ApiError::bad_request(UNIT_ERROR));
    }
    let unit = match &b[b.len() - 2..] {
        b"km" => "km",
        b"mi" => "mi",
        _ => return Err(ApiError::bad_request(UNIT_ERROR)),
    };
    let dist = split(raw, unit);
    if dist.len() != 1 || !is_float(&dist[0]) {
        return Err(ApiError::bad_request(msg));
    }
    Ok((dist[0].clone(), unit))
}

/// The `([lat, lng], radius: 1 km, exact_filter_radius: 5 km)` format, one or a `[...]` list
/// (src/filter.cpp:186). Every `(` in the value counts as one geo value.
fn parse_geopoint_filter_value(raw: &str, msg: &str, filter: &mut Filter) -> ApiResult<()> {
    let b = raw.as_bytes();
    let err = || ApiError::bad_request(msg);
    let open_parenthesis_count = b.iter().filter(|&&c| c == b'(').count();
    if open_parenthesis_count < 1 {
        return Err(err());
    }
    filter.comparators.push(NumComparator::LessThanEquals);
    let is_multivalued = at(b, 0) == b'[';
    let mut i = usize::from(is_multivalued);

    for _ in 0..open_parenthesis_count {
        if is_multivalued {
            i = find_byte(b, b'(', i).ok_or_else(err)?;
        }
        i += 1;
        if i >= b.len() {
            return Err(err());
        }
        let value_end_index = find_byte(b, b')', i).ok_or_else(err)?;
        // Bytes: `i` can sit inside a multi-byte character; then the value does not start with `[`.
        let vb = trim_bytes(&b[i..value_end_index]);
        if vb.first() != Some(&b'[') {
            return Err(err());
        }
        let close = find_byte(vb, b']', 1).ok_or_else(err)?;
        let points_str = std::str::from_utf8(&vb[1..close]).map_err(|_| err())?;
        let geo_points = split(points_str, ",");
        if geo_points.len() < 2 || !geo_points.len().is_multiple_of(2) {
            return Err(err());
        }
        let is_polygon = geo_points.len() > 2;
        if geo_points.iter().any(|p| p == "nan" || p == "NaN" || !is_float(p)) {
            return Err(err());
        }
        if is_polygon {
            filter.values.push(points_str.to_string());
        }

        // Options after the points: `, radius: 1km, exact_filter_radius: 100km`. `find` cannot miss here; npos + 1
        // would wrap to 0 in v31.
        i = find_byte(b, b']', i).map_or(0, |p| p + 1);
        let options_str = String::from_utf8_lossy(b.get(i..value_end_index).unwrap_or_else(|| &b[i.min(b.len())..]));
        let options = split(&options_str, ",");
        if options.is_empty() {
            if !is_polygon {
                return Err(err());
            }
            filter.params.push(json!({ EXACT_GEO_FILTER_RADIUS_KEY: DEFAULT_EXACT_GEO_FILTER_RADIUS_VALUE }));
            continue;
        }

        let mut is_radius_present = false;
        for option in &options {
            let key_value = split(option, ":");
            if key_value.len() < 2 {
                continue;
            }
            if key_value[0] == GEO_FILTER_RADIUS_KEY && !is_polygon {
                is_radius_present = true;
                let (distance, unit) = distance_and_unit(&key_value[1], msg)?;
                filter.values.push(format!("{points_str}, {distance}, {unit}"));
            } else if key_value[0] == EXACT_GEO_FILTER_RADIUS_KEY {
                let (distance, unit) = distance_and_unit(&key_value[1], msg)?;
                // `double r = std::stof(distance)`: float precision, then scaled as a double.
                let mut exact_under_radius = f64::from(stof(&distance));
                exact_under_radius *= if unit == "km" { 1000.0 } else { 1609.34 };
                filter.params.push(json!({ EXACT_GEO_FILTER_RADIUS_KEY: exact_under_radius }));
                if is_polygon || is_radius_present {
                    break;
                }
            }
        }
        if !is_radius_present && !is_polygon {
            return Err(err());
        }
        if filter.params.len() < filter.values.len() {
            filter.params.push(json!({ EXACT_GEO_FILTER_RADIUS_KEY: DEFAULT_EXACT_GEO_FILTER_RADIUS_VALUE }));
        }
    }
    Ok(())
}
