//! 将 `.bbmodel`（格式版本 5.0+）校验并转换为衣橱模型 JSON，上限与 `wardrobe` 一致。

use super::bbmodel_joint::{
    check_inside, game_vec3, has_tag, parse_keys, parse_spring, parse_tags, strip_tags, tag_value,
    vec3_opt,
};
use super::bbmodel_part::{bone_spec, convert_part};
use mw_scene::voxel::figure::wardrobe::valid_id;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAX_PARTS: usize = 128;
pub(super) const MAX_JOINTS: usize = 32;

struct JointRaw {
    group: Value,
    uuid: String,
    raw_name: String,
    parent: String,
    pivot: [f64; 3],
}

fn format_version(model: &Value) -> f64 {
    match model.get("meta").and_then(|m| m.get("format_version")) {
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn merge_group(node: &Map<String, Value>, groups: &BTreeMap<String, &Value>) -> Value {
    let mut merged = node.clone();
    if let Some(uid) = node.get("uuid").and_then(Value::as_str) {
        if let Some(Value::Object(def)) = groups.get(uid) {
            for (k, v) in def {
                merged.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(merged)
}

#[allow(clippy::too_many_arguments)]
fn walk_outliner(
    nodes: &[Value],
    parent: Option<&str>,
    groups: &BTreeMap<String, &Value>,
    elements: &BTreeMap<String, &Value>,
    owner: &mut BTreeMap<String, Option<String>>,
    tips: &mut BTreeMap<String, [f64; 3]>,
    joints: &mut BTreeMap<String, JointRaw>,
    seen_bones: &mut BTreeSet<String>,
) -> Result<(), String> {
    for node in nodes {
        if let Some(uid) = node.as_str() {
            if let Some(elem) = elements.get(uid) {
                let tags = parse_tags(elem.get("name").and_then(Value::as_str).unwrap_or(""));
                if has_tag(&tags, "tip") {
                    let from = vec3_opt(elem.get("from"))?;
                    let to = vec3_opt(elem.get("to"))?;
                    let Some(p) = parent else {
                        return Err("[tip] must sit inside a joint group".into());
                    };
                    tips.insert(
                        p.to_owned(),
                        [
                            (from[0] + to[0]) * 0.5,
                            (from[1] + to[1]) * 0.5,
                            (from[2] + to[2]) * 0.5,
                        ],
                    );
                } else {
                    owner.insert(uid.to_owned(), parent.map(str::to_owned));
                }
            }
            continue;
        }
        let Some(obj) = node.as_object() else {
            return Err("invalid outliner entry".into());
        };
        let group = merge_group(obj, groups);
        if group.get("export") == Some(&Value::Bool(false)) {
            continue;
        }
        let uuid = group
            .get("uuid")
            .and_then(Value::as_str)
            .ok_or_else(|| "group missing uuid".to_owned())?
            .to_owned();
        let raw_name = group
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let name = strip_tags(&raw_name);
        let pivot = game_vec3(vec3_opt(group.get("origin"))?);
        if let Some((exp_parent, exp_pivot)) = bone_spec(&name) {
            if !seen_bones.insert(name.clone()) {
                return Err(format!("duplicate bone group {name}"));
            }
            let rot = vec3_opt(group.get("rotation"))?;
            let moved = (0..3).any(|i| (pivot[i] - exp_pivot[i]).abs() > 1e-3);
            if parent != exp_parent || moved || rot.iter().any(|v| v.abs() > 1e-4) {
                return Err(format!("bone {name} cannot move, rotate, or reparent"));
            }
        } else {
            if !valid_id(&name) || joints.contains_key(&name) {
                return Err(format!("invalid or duplicate joint name {raw_name}"));
            }
            let Some(p) = parent else {
                return Err(format!("joint {name} must sit inside a bone group"));
            };
            joints.insert(
                name.clone(),
                JointRaw {
                    group: group.clone(),
                    uuid,
                    raw_name,
                    parent: p.to_owned(),
                    pivot,
                },
            );
        }
        if let Some(children) = obj.get("children").and_then(Value::as_array) {
            walk_outliner(
                children,
                Some(&name),
                groups,
                elements,
                owner,
                tips,
                joints,
                seen_bones,
            )?;
        }
    }
    Ok(())
}

fn place_joint(
    name: &str,
    joints: &BTreeMap<String, JointRaw>,
    tips: &BTreeMap<String, [f64; 3]>,
    animations: &[Value],
    placed: &mut BTreeSet<String>,
    out: &mut Vec<Value>,
) -> Result<(), String> {
    if !placed.insert(name.to_owned()) {
        return Ok(());
    }
    let raw = &joints[name];
    if bone_spec(&raw.parent).is_none() {
        place_joint(&raw.parent, joints, tips, animations, placed, out)?;
    }
    check_inside(&raw.pivot, name)?;
    let mut obj = Map::new();
    obj.insert("name".into(), json!(name));
    obj.insert("parent".into(), json!(raw.parent));
    obj.insert("pivot".into(), json!(raw.pivot));
    let keys = parse_keys(&raw.group, &raw.uuid, animations, name)?;
    if !keys.is_empty() {
        obj.insert("keys".into(), Value::Array(keys));
    }
    if let Some(spring_spec) = tag_value(&parse_tags(&raw.raw_name), "spring") {
        let spring = parse_spring(spring_spec, raw.pivot, tips.get(name).copied(), name)?;
        obj.insert("spring".into(), spring);
    }
    out.push(Value::Object(obj));
    Ok(())
}

/// 将 `.bbmodel` JSON 转换为符合 `wardrobe.json` 规范的单个条目。
pub(super) fn to_wardrobe_entry(
    text: &str,
    name: &str,
    style: &str,
    replace: bool,
) -> Result<Value, String> {
    let model: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let ver = format_version(&model);
    if !ver.is_finite() || ver < 5.0 {
        return Err("format_version must be >= 5.0".into());
    }
    let tex_names: Vec<String> = model
        .get("textures")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|t| {
                    let raw = t.get("name").and_then(Value::as_str).unwrap_or("");
                    raw.strip_suffix(".png").unwrap_or(raw).to_owned()
                })
                .collect()
        })
        .unwrap_or_default();
    let groups_arr = model.get("groups").and_then(Value::as_array);
    let groups: BTreeMap<String, &Value> = groups_arr
        .into_iter()
        .flatten()
        .filter_map(|g| Some((g.get("uuid")?.as_str()?.to_owned(), g)))
        .collect();
    let elems_arr = model.get("elements").and_then(Value::as_array);
    let elements: BTreeMap<String, &Value> = elems_arr
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e.get("uuid")?.as_str()?.to_owned(), e)))
        .collect();
    let outliner = model
        .get("outliner")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing outliner".to_owned())?;

    let (mut owner, mut tips, mut joints_raw, mut seen_bones) = (
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeSet::new(),
    );
    walk_outliner(
        outliner,
        None,
        &groups,
        &elements,
        &mut owner,
        &mut tips,
        &mut joints_raw,
        &mut seen_bones,
    )?;

    let animations = model
        .get("animations")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut order: Vec<String> = groups_arr
        .into_iter()
        .flatten()
        .filter_map(|g| Some(strip_tags(g.get("name")?.as_str()?)))
        .filter(|n| joints_raw.contains_key(n))
        .collect();
    for k in joints_raw.keys() {
        if !order.contains(k) {
            order.push(k.clone());
        }
    }
    let (mut placed, mut joints) = (BTreeSet::new(), Vec::new());
    for joint_name in &order {
        place_joint(
            joint_name,
            &joints_raw,
            &tips,
            animations,
            &mut placed,
            &mut joints,
        )?;
    }

    let mut parts = Vec::new();
    for elem in elems_arr.into_iter().flatten() {
        let Some(uid) = elem.get("uuid").and_then(Value::as_str) else {
            continue;
        };
        if !owner.contains_key(uid) || elem.get("export") == Some(&Value::Bool(false)) {
            continue;
        }
        let tags = parse_tags(elem.get("name").and_then(Value::as_str).unwrap_or(""));
        if has_tag(&tags, "base") {
            continue;
        }
        let kind = elem.get("type").and_then(Value::as_str).unwrap_or("cube");
        if kind == "mesh" {
            return Err("only cube elements are allowed".into());
        }
        if kind != "cube" {
            continue;
        }
        let parent = owner[uid]
            .as_deref()
            .ok_or_else(|| "cube must sit inside a bone or joint group".to_owned())?;
        parts.push(convert_part(elem, parent, &tex_names)?);
    }
    if !(1..=MAX_PARTS).contains(&parts.len()) {
        return Err(format!(
            "parts must be 1..={MAX_PARTS}, got {}",
            parts.len()
        ));
    }
    if joints.len() > MAX_JOINTS {
        return Err(format!(
            "joints must be <= {MAX_JOINTS}, got {}",
            joints.len()
        ));
    }
    let mut entry = json!({ "name": name, "style": style, "replace": replace, "parts": parts });
    if !joints.is_empty() {
        entry["joints"] = Value::Array(joints);
    }
    Ok(entry)
}
