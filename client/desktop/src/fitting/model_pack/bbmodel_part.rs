//! `.bbmodel` 长方体部件转换：检查旋转、拉伸、厚度、六面贴图与标记。

use super::bbmodel_joint::{
    check_inside, game_vec3, has_tag, parse_tags, strip_tags, tag_value, tidy, vec3_opt,
};
use mw_scene::voxel::figure::TILE_NAMES;
use serde_json::{json, Map, Value};

const BONES: [(&str, Option<&str>, [f64; 3]); 11] = [
    ("hips", None, [0.0, 31.0, 0.0]),
    ("torso", Some("hips"), [0.0, 33.0, 0.0]),
    ("head", Some("torso"), [0.0, 55.0, 0.0]),
    ("arm_l", Some("torso"), [-11.5, 53.0, 0.0]),
    ("arm_r", Some("torso"), [11.5, 53.0, 0.0]),
    ("fore_l", Some("arm_l"), [-11.8, 42.0, 0.0]),
    ("fore_r", Some("arm_r"), [11.8, 42.0, 0.0]),
    ("thigh_l", Some("hips"), [-4.5, 31.0, 0.0]),
    ("thigh_r", Some("hips"), [4.5, 31.0, 0.0]),
    ("shin_l", Some("thigh_l"), [-4.5, 16.5, 0.0]),
    ("shin_r", Some("thigh_r"), [4.5, 16.5, 0.0]),
];

pub(super) fn bone_spec(name: &str) -> Option<(Option<&'static str>, [f64; 3])> {
    BONES
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, p, piv)| (*p, *piv))
}

const FACES: [(&str, &str); 6] = [
    ("north", "front"),
    ("south", "back"),
    ("east", "right"),
    ("west", "left"),
    ("up", "top"),
    ("down", "bottom"),
];

pub(super) fn convert_part(
    elem: &Value,
    parent: &str,
    tex_names: &[String],
) -> Result<Value, String> {
    let raw_name = elem.get("name").and_then(Value::as_str).unwrap_or("");
    let tags = parse_tags(raw_name);
    let label = if raw_name.is_empty() {
        elem.get("uuid").and_then(Value::as_str).unwrap_or("part")
    } else {
        raw_name
    };
    let name = strip_tags(raw_name);
    if name.is_empty() {
        return Err(format!("{label}: part must have a name"));
    }
    if has_tag(&tags, "pivot") {
        return Err(format!("{name}: [pivot] is unsupported; use a joint group"));
    }
    let rot = vec3_opt(elem.get("rotation"))?;
    if rot.iter().any(|v| v.abs() > 1e-4) {
        return Err(format!("{label}: cubes cannot be rotated"));
    }
    if let Some(stretch) = elem.get("stretch").and_then(Value::as_array) {
        if stretch
            .iter()
            .any(|v| v.as_f64().is_none_or(|s| (s - 1.0).abs() > 1e-4))
        {
            return Err(format!("{label}: stretch is unsupported"));
        }
    }
    let inflate = elem.get("inflate").and_then(Value::as_f64).unwrap_or(0.0);
    if !inflate.is_finite() {
        return Err(format!("{label}: invalid inflate value"));
    }
    let a = vec3_opt(elem.get("from"))?;
    let b = vec3_opt(elem.get("to"))?;
    let lo_bb: [f64; 3] = std::array::from_fn(|i| a[i].min(b[i]) - inflate);
    let hi_bb: [f64; 3] = std::array::from_fn(|i| a[i].max(b[i]) + inflate);
    if (0..3).any(|i| hi_bb[i] - lo_bb[i] < 1e-4) {
        return Err(format!("{label}: zero-thickness cube is unsupported"));
    }
    let lo = game_vec3(lo_bb);
    let hi = game_vec3(hi_bb);
    check_inside(&lo, label)?;
    check_inside(&hi, label)?;

    let faces_obj = elem
        .get("faces")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{label}: missing faces"))?;
    let mut mapped: Vec<(&str, &str)> = Vec::with_capacity(6);
    for (bb_face, game_face) in FACES {
        let tex_val = faces_obj.get(bb_face).and_then(|f| f.get("texture"));
        let idx = match tex_val {
            Some(Value::Number(n)) => n.as_u64().and_then(|v| usize::try_from(v).ok()),
            _ => None,
        }
        .ok_or_else(|| format!("{label}: face {bb_face} missing texture"))?;
        let slot = tex_names
            .get(idx)
            .ok_or_else(|| format!("{label}: texture index {idx} out of bounds"))?;
        if !TILE_NAMES.contains(&slot.as_str()) {
            return Err(format!("{label}: unknown texture slot {slot}"));
        }
        mapped.push((game_face, slot.as_str()));
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for &(_, slot) in &mapped {
        if let Some((_, c)) = counts.iter_mut().find(|(s, _)| *s == slot) {
            *c += 1;
        } else {
            counts.push((slot, 1));
        }
    }
    let main_tex = counts
        .into_iter()
        .max_by_key(|(_, c)| *c)
        .map(|(s, _)| s)
        .unwrap();
    let mut obj = Map::new();
    obj.insert("name".into(), json!(name));
    obj.insert("parent".into(), json!(parent));
    obj.insert("from".into(), json!(lo));
    obj.insert("to".into(), json!(hi));
    obj.insert("texture".into(), json!(main_tex));
    let mut overrides = Map::new();
    for (side, slot) in mapped {
        if slot != main_tex {
            overrides.insert(side.into(), json!(slot));
        }
    }
    if !overrides.is_empty() {
        obj.insert("faces".into(), Value::Object(overrides));
    }
    if has_tag(&tags, "glow") {
        obj.insert("glow".into(), json!(true));
    }
    if let Some(uv_spec) = tag_value(&tags, "uv") {
        let uv: Vec<f64> = uv_spec
            .split_whitespace()
            .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite()))
            .collect::<Option<_>>()
            .filter(|v: &Vec<f64>| v.len() == 4)
            .ok_or_else(|| format!("{label}: [uv] requires 4 numbers"))?;
        obj.insert(
            "uv".into(),
            json!(uv.into_iter().map(tidy).collect::<Vec<_>>()),
        );
    }
    Ok(Value::Object(obj))
}
