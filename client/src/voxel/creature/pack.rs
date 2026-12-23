//! 从材质包 `models/creatures.json` 读取生物部件表与骨骼定义。

use super::pose::{builtin_bones, builtin_lie, Bone, BoneSpec, BONES, BONE_NAMES};
use super::{Species, TILE_SLOTS};
use crate::voxel::model_json::{
    parse_box, parse_faces, parse_header, parse_uv, parse_vec3, topo_order,
};
use crate::voxel::models::Models;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::sync::Arc;

/// 材质包里定义的单个生物部件（单位 1/40 格）。
#[derive(Clone, Debug, PartialEq)]
pub struct CreaturePart {
    /// 部件名称。
    pub name: String,
    /// 所属骨骼。
    pub bone: Bone,
    /// 可选独立转轴点（1/40 格）；为空时沿用所属骨骼的转轴点。
    pub pivot: Option<[f32; 3]>,
    /// 盒子最小角（1/40 格）。
    pub lo: [f32; 3],
    /// 盒子最大角（1/40 格）。
    pub hi: [f32; 3],
    /// 六面贴图槽下标（`+X,-X,+Y,-Y,+Z(背),-Z(前)`），对应 [`TILE_SLOTS`]。
    pub faces: [u8; 6],
    /// 是否自发光。
    pub glow: bool,
    /// 可选 UV 范围 `[u0, v0, u1, v1]`（`0..=1`）；为空时使用整张贴图。
    pub uv: Option<[f32; 4]>,
}

/// 一种生物的完整部件表与骨骼表。
#[derive(Clone, Debug, PartialEq)]
pub struct CreatureModel {
    /// 趴下时身体整体下移距离（1/40 格）。
    pub lie_drop: f32,
    /// 各骨骼的父子关系与转轴点。
    pub bones: [BoneSpec; BONES],
    /// 骨骼拓扑计算顺序。
    pub(super) order: [usize; BONES],
    /// 部件列表。
    pub parts: Vec<CreaturePart>,
}

/// 材质包里的生物模型覆写表；缺失或无效的种类自动回退到内置表。
#[derive(Clone, Debug, Default)]
pub struct CreatureBook {
    models: [Option<Arc<CreatureModel>>; Species::ALL.len()],
}

impl CreatureBook {
    /// 解析 `models/creatures.json`。单个种类出错时记录警告并跳过，不中断其余种类。
    pub fn parse(json: &str) -> (Self, Vec<String>) {
        let mut book = Self::default();
        let mut warnings = Vec::new();
        let root: Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("JSON 解析失败：{e}"));
                return (book, warnings);
            }
        };
        let table = match parse_header(&root, "creatures.json") {
            Ok(t) => t,
            Err(e) => {
                warnings.push(e);
                return (book, warnings);
            }
        };
        for (key, _) in table {
            let Some(species) = species_from_key(key) else {
                warnings.push(format!("未知生物种类 {key}，已跳过"));
                continue;
            };
            let mut visiting = BTreeSet::new();
            match resolve_model(key, species, table, &mut visiting) {
                Ok(model) => book.models[species.index()] = Some(Arc::new(model)),
                Err(err) => warnings.push(format!("{key}：{err}，回退到内置模型")),
            }
        }
        (book, warnings)
    }

    /// 取指定种类的材质包模型；未覆写时返回 `None`。
    pub fn get(&self, species: Species) -> Option<Arc<CreatureModel>> {
        self.models[species.index()].clone()
    }

    /// 已有覆写的种类数量。
    pub fn len(&self) -> usize {
        self.models.iter().filter(|m| m.is_some()).count()
    }

    /// 是否没有任何覆写。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Models {
    /// 读取 `models/creatures.json` 覆写生物部件表；返回需记录的警告，无效条目自动回退。
    pub fn add_creatures(&mut self, json: &str) -> Vec<String> {
        let (book, warnings) = CreatureBook::parse(json);
        self.creatures = book;
        warnings
    }
}

fn species_from_key(key: &str) -> Option<Species> {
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

fn resolve_model(
    key: &str,
    species: Species,
    table: &Map<String, Value>,
    visiting: &mut BTreeSet<String>,
) -> Result<CreatureModel, String> {
    if !visiting.insert(key.to_owned()) {
        return Err(format!("extends 存在循环引用：{key}"));
    }
    let obj = table
        .get(key)
        .and_then(Value::as_object)
        .ok_or_else(|| "模型定义须为对象".to_string())?;
    let (mut lie_drop, mut bones, mut parts) = if let Some(ext) = obj.get("extends") {
        let base_key = ext
            .as_str()
            .ok_or_else(|| "extends 须为字符串".to_string())?;
        let base_species =
            species_from_key(base_key).ok_or_else(|| format!("extends 指向未知生物 {base_key}"))?;
        if !table.contains_key(base_key) {
            return Err(format!("extends 缺少基础生物 {base_key}"));
        }
        let base = resolve_model(base_key, base_species, table, visiting)?;
        (base.lie_drop, base.bones, base.parts)
    } else {
        (builtin_lie(species), builtin_bones(species), Vec::new())
    };
    visiting.remove(key);

    if let Some(lie) = obj.get("lie_drop") {
        let v = lie
            .as_f64()
            .filter(|n| n.is_finite() && *n >= 0.0)
            .ok_or_else(|| "lie_drop 须为非负有限数字".to_string())?;
        lie_drop = v as f32;
    }
    if let Some(bones_val) = obj.get("bones") {
        apply_bones(&mut bones, bones_val)?;
    }
    let parents: [Option<usize>; BONES] = bones.map(|b| b.parent.map(|p| p as usize));
    let order = topo_order(&parents, &BONE_NAMES)?;

    if let Some(parts_val) = obj.get("parts") {
        let list = parts_val
            .as_array()
            .ok_or_else(|| "parts 须为数组".to_string())?;
        for (idx, item) in list.iter().enumerate() {
            parts.push(parse_part(item, &format!("parts[{idx}]"))?);
        }
    }
    if parts.is_empty() {
        return Err("parts 不能为空".into());
    }
    Ok(CreatureModel {
        lie_drop,
        bones,
        order,
        parts,
    })
}

fn apply_bones(bones: &mut [BoneSpec; BONES], val: &Value) -> Result<(), String> {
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

fn parse_part(val: &Value, label: &str) -> Result<CreaturePart, String> {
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
