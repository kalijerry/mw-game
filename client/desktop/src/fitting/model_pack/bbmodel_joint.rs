//! `.bbmodel` 标签、关键帧与弹簧解析辅助。

use serde_json::{json, Value};

pub(super) const SCALE: f64 = 40.0 / 16.0;

pub(super) fn tidy(v: f64) -> f64 {
    let r = (v * 10_000.0).round() / 10_000.0;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

pub(super) fn game_vec3(v: [f64; 3]) -> [f64; 3] {
    [tidy(v[0] * SCALE), tidy(v[1] * SCALE), tidy(v[2] * SCALE)]
}

pub(super) fn check_inside(p: &[f64], label: &str) -> Result<(), String> {
    if p.iter()
        .all(|v| v.is_finite() && (-160.0..=160.0).contains(v))
    {
        Ok(())
    } else {
        Err(format!(
            "{label}: coordinate outside -160..=160 (game units)"
        ))
    }
}

/// 解析名字里的 `[tag]` / `[tag value]` 标记。
pub(super) fn parse_tags(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = raw;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            break;
        };
        let inside = after[..close].trim();
        if let Some((k, v)) = inside.split_once(char::is_whitespace) {
            out.push((k.to_owned(), v.trim().to_owned()));
        } else if !inside.is_empty() {
            out.push((inside.to_owned(), String::new()));
        }
        rest = &after[close + 1..];
    }
    out
}

pub(super) fn tag_value<'a>(tags: &'a [(String, String)], key: &str) -> Option<&'a str> {
    tags.iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

pub(super) fn has_tag(tags: &[(String, String)], key: &str) -> bool {
    tags.iter().any(|(k, _)| k == key)
}

pub(super) fn strip_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_owned()
}

pub(super) fn vec3_opt(val: Option<&Value>) -> Result<[f64; 3], String> {
    let Some(val) = val else {
        return Ok([0.0; 3]);
    };
    let arr = val
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| "expected 3-element vector".to_owned())?;
    let mut out = [0.0; 3];
    for (dst, item) in out.iter_mut().zip(arr) {
        let num = item
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or_else(|| "expected finite number in vector".to_owned())?;
        *dst = num;
    }
    Ok(out)
}

fn turn_matrix(deg: [f64; 3]) -> [f64; 9] {
    let (a, d) = (deg[0].to_radians().cos(), deg[0].to_radians().sin());
    let (b, e) = (deg[1].to_radians().cos(), deg[1].to_radians().sin());
    let (c, f) = (deg[2].to_radians().cos(), deg[2].to_radians().sin());
    [
        b * c,
        -b * f,
        e,
        a * f + d * e * c,
        a * c - d * e * f,
        -d * b,
        d * f - a * e * c,
        d * c + a * e * f,
        a * b,
    ]
}

fn same_turn(a: [f64; 3], b: [f64; 3]) -> bool {
    turn_matrix(a)
        .iter()
        .zip(turn_matrix(b))
        .all(|(x, y)| (x - y).abs() < 1e-4)
}

fn axis_value(point: &Value, key: &str, label: &str) -> Result<f64, String> {
    match point.get(key) {
        None | Some(Value::Null) => Ok(0.0),
        Some(Value::Number(n)) => n
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("{label}: keyframe value must be finite")),
        Some(Value::String(s)) => {
            if s.trim().is_empty() {
                Ok(0.0)
            } else {
                s.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("{label}: keyframe only accepts numbers"))
            }
        }
        Some(_) => Err(format!("{label}: keyframe only accepts numbers")),
    }
}

pub(super) fn parse_keys(
    group: &Value,
    uuid: &str,
    animations: &[Value],
    label: &str,
) -> Result<Vec<Value>, String> {
    let mut found: Vec<[f64; 4]> = Vec::new();
    for anim in animations {
        let Some(frames) = anim
            .get("animators")
            .and_then(|a| a.get(uuid))
            .and_then(|a| a.get("keyframes"))
            .and_then(Value::as_array)
            .filter(|arr| !arr.is_empty())
        else {
            continue;
        };
        if !found.is_empty() {
            return Err(format!("{label}: joint can only animate in one clip"));
        }
        let mut sorted: Vec<(f64, &Value)> = Vec::with_capacity(frames.len());
        for frame in frames {
            if frame.get("channel").and_then(Value::as_str) != Some("rotation") {
                return Err(format!("{label}: joint animation must use rotation only"));
            }
            let interp = frame
                .get("interpolation")
                .and_then(Value::as_str)
                .unwrap_or("linear");
            if interp != "linear" {
                return Err(format!("{label}: keyframes must use linear interpolation"));
            }
            let time = frame
                .get("time")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("{label}: invalid keyframe time"))?;
            sorted.push((time, frame));
        }
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (time, frame) in sorted {
            let point = frame
                .get("data_points")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .ok_or_else(|| format!("{label}: keyframe missing data_points"))?;
            let x = axis_value(point, "x", label)?;
            let y = axis_value(point, "y", label)?;
            let z = axis_value(point, "z", label)?;
            found.push([tidy(time), tidy(x), tidy(y), tidy(z)]);
        }
    }
    let still = vec3_opt(group.get("rotation"))?;
    if still.iter().any(|v| v.abs() > 1e-4) {
        if !found.is_empty() {
            return Err(format!(
                "{label}: use group rotation or animation, not both"
            ));
        }
        if still.iter().any(|v| v.abs() > 360.0) {
            return Err(format!("{label}: rotation angle outside -360..=360"));
        }
        return Ok(vec![json!([
            0,
            tidy(still[0]),
            tidy(still[1]),
            tidy(still[2])
        ])]);
    }
    if found.is_empty() {
        return Ok(Vec::new());
    }
    if found.len() > 64 {
        return Err(format!("{label}: too many keyframes (max 64)"));
    }
    if found[0][0] != 0.0 || found.last().is_some_and(|k| k[0] > 60.0) {
        return Err(format!(
            "{label}: keyframes must start at 0s and end <= 60s"
        ));
    }
    if found.windows(2).any(|w| w[1][0] <= w[0][0]) {
        return Err(format!("{label}: keyframe times must strictly increase"));
    }
    if found.iter().any(|k| k[1..].iter().any(|v| v.abs() > 360.0)) {
        return Err(format!("{label}: keyframe angle outside -360..=360"));
    }
    if found.len() > 1 {
        let s = found[0];
        let e = found[found.len() - 1];
        if !same_turn([s[1], s[2], s[3]], [e[1], e[2], e[3]]) {
            return Err(format!(
                "{label}: loop keyframes must start and end at same pose"
            ));
        }
    }
    Ok(found.into_iter().map(|k| json!(k)).collect())
}

pub(super) fn parse_spring(
    spec: &str,
    pivot: [f64; 3],
    tip_bb: Option<[f64; 3]>,
    label: &str,
) -> Result<Value, String> {
    let nums: Vec<f64> = spec
        .split_whitespace()
        .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{label}: expected [spring freq damp limit]"))?;
    let [freq, damp, limit] = nums.as_slice() else {
        return Err(format!("{label}: expected [spring freq damp limit]"));
    };
    if !(0.5..=10.0).contains(freq) || !(0.05..=1.0).contains(damp) || !(1.0..=85.0).contains(limit)
    {
        return Err(format!(
            "{label}: spring requires freq 0.5..=10, damp 0.05..=1, limit 1..=85"
        ));
    }
    let tip = tip_bb
        .map(game_vec3)
        .ok_or_else(|| format!("{label}: spring joint requires a [tip] cube"))?;
    check_inside(&tip, label)?;
    let dist =
        ((tip[0] - pivot[0]).powi(2) + (tip[1] - pivot[1]).powi(2) + (tip[2] - pivot[2]).powi(2))
            .sqrt();
    if dist < 0.1 {
        return Err(format!(
            "{label}: [tip] must be at least 0.1 units from pivot"
        ));
    }
    Ok(json!({
        "tip": tip,
        "frequency": tidy(*freq),
        "damping": tidy(*damp),
        "limit": tidy(*limit),
    }))
}
