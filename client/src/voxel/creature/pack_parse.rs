//! `creatures.json` 里单项字段的解析：骨骼、部件和贴图名。

use super::pack::CreaturePart;
use super::pose::{Bone, BoneSpec, BONES, BONE_NAMES};
use super::{Species, TILE_SLOTS};
use crate::voxel::model_json::{parse_box, parse_faces, parse_uv, parse_vec3};
use serde_json::Value;

pub(super) fn species_from_key(key: &str) -> Option<Species> {
    Species::ALL.into_iter().find(|s| s.key() == key)
}

fn bone_from_key(key: &str) -> Option<Bone> {
    let idx = BONE_NAMES.iter().position(|&n| n == key)?;
    Some(match idx {
        0 => Bone::Body,
        1 => Bone::Head,
        2 => Bone::Tail,
        3 => Bone::LegFL,
        4 => Bone::LegFR,
        5 => Bone::LegBL,
        6 => Bone::LegBR,
        7 => Bone::WingL,
        8 => Bone::WingR,
        _ => Bone::Orbit,
    })
}

fn slot_from_key(key: &str) -> Option<u8> {
    TILE_SLOTS.iter().position(|&s| s == key).map(|i| i as u8)
}

pub(super) fn parse_tiles(val: &Value) -> Result<[String; 6], String> {
    let names: Vec<String> = val
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned))
        .ok_or_else(|| "tiles 须为数组".to_string())?
        .collect();
    names
        .try_into()
        .map_err(|_| "tiles 须是六个贴图名".to_string())
}

pub(super) fn apply_bones(bones: &mut [BoneSpec; BONES], val: &Value) -> Result<(), String> {
    let map = val
        .as_object()
        .ok_or_else(|| "bones 须为对象".to_string())?;
    for (name, entry) in map {
        let bone = bone_from_key(name).ok_or_else(|| format!("未知骨骼 {name}"))?;
        let obj = entry
            .as_object()
            .ok_or_else(|| format!("bones.{name} 须为对象"))?;
        let spec = &mut bones[bone as usize];
        if let Some(parent_val) = obj.get("parent") {
            spec.parent = if parent_val.is_null() {
                None
            } else {
                let p_name = parent_val
                    .as_str()
                    .ok_or_else(|| format!("bones.{name}.parent 须为字符串或 null"))?;
                Some(
                    bone_from_key(p_name)
                        .ok_or_else(|| format!("bones.{name}.parent 未知骨骼 {p_name}"))?,
                )
            };
        }
        if let Some(pivot_val) = obj.get("pivot") {
            spec.pivot = parse_vec3(pivot_val, &format!("bones.{name}.pivot"))?;
        }
    }
    Ok(())
}

pub(super) fn parse_part(val: &Value, label: &str) -> Result<CreaturePart, String> {
    let obj = val.as_object().ok_or_else(|| format!("{label} 须为对象"))?;
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{label} 缺少 name"))?
        .to_owned();
    let parent_name = obj
        .get("parent")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{label} ({name}) 缺少 parent"))?;
    let bone = bone_from_key(parent_name)
        .ok_or_else(|| format!("{label} ({name}) 未知父骨骼 {parent_name}"))?;
    let (lo, hi) = parse_box(obj, &format!("{label} ({name})"))?;
    let pivot = match obj.get("pivot") {
        Some(v) => Some(parse_vec3(v, &format!("{label} ({name}).pivot"))?),
        None => None,
    };
    let faces = parse_faces(obj, &slot_from_key, &format!("{label} ({name})"))?;
    let glow = match obj.get("glow") {
        Some(v) => v
            .as_bool()
            .ok_or_else(|| format!("{label} ({name}).glow 须为布尔值"))?,
        None => false,
    };
    let uv = parse_uv(obj.get("uv"), &format!("{label} ({name})"))?;
    Ok(CreaturePart {
        name,
        bone,
        pivot,
        lo,
        hi,
        faces,
        glow,
        uv,
    })
}
