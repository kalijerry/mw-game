//! 从材质包 `models/players.json` 读取人物部件表与骨骼定义。

use super::style::{builtin_bones, Bone, BoneSpec, Style, BONE_NAMES, TILE_NAMES};
use super::wardrobe::WardrobeEntry;
use crate::voxel::model_json::{
    parse_box, parse_faces, parse_header, parse_uv, parse_vec3, topo_order,
};
use crate::voxel::models::Models;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 材质包里定义的单个人物部件（单位 1/40 格）。
#[derive(Clone, Debug, PartialEq)]
pub struct FigurePart {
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
    /// 六面贴图槽下标（`+X,-X,+Y,-Y,+Z(背),-Z(前)`），对应 [`TILE_NAMES`]。
    pub faces: [u8; 6],
    /// 是否自发光。
    pub glow: bool,
    /// 可选 UV 范围 `[u0, v0, u1, v1]`（`0..=1`）；为空时使用整张贴图。
    pub uv: Option<[f32; 4]>,
}

/// 一套人物外观的完整部件表与骨骼表。
#[derive(Clone, Debug, PartialEq)]
pub struct FigureModel {
    /// 各骨骼的父子关系与转轴点。
    pub bones: [BoneSpec; Bone::COUNT],
    /// 骨骼拓扑计算顺序。
    pub(super) order: [usize; Bone::COUNT],
    /// 部件列表。
    pub parts: Vec<FigurePart>,
}

/// 材质包里的人物模型覆写表；缺失或无效的外观自动回退到内置表。
#[derive(Clone, Debug, Default)]
pub struct FigureBook {
    models: [Option<Arc<FigureModel>>; Style::ALL.len()],
    pub(super) wardrobe: BTreeMap<String, WardrobeEntry>,
}

impl FigureBook {
    /// 解析 `models/players.json`。单个外观出错时记录警告并跳过，不中断其余外观。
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
        let table = match parse_header(&root, "players.json") {
            Ok(t) => t,
            Err(e) => {
                warnings.push(e);
                return (book, warnings);
            }
        };
        for (key, _) in table {
            let Some(style) = style_from_key(key) else {
                warnings.push(format!("未知人物外观 {key}，已跳过"));
                continue;
            };
            let mut visiting = BTreeSet::new();
            match resolve_model(key, table, &mut visiting) {
                Ok(model) => book.models[style as usize] = Some(Arc::new(model)),
                Err(err) => warnings.push(format!("{key}：{err}，回退到内置模型")),
            }
        }
        (book, warnings)
    }

    /// 取指定外观的材质包模型；未覆写时返回 `None`。
    pub fn get(&self, style: Style) -> Option<Arc<FigureModel>> {
        self.models[style as usize].clone()
    }

    /// 已有覆写的外观数量。
    pub fn len(&self) -> usize {
        self.models.iter().filter(|m| m.is_some()).count()
    }

    /// 是否没有任何覆写。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Models {
    /// 读取 `models/players.json` 覆写人物部件表；返回需记录的警告，无效条目自动回退。
    pub fn add_figures(&mut self, json: &str) -> Vec<String> {
        let (book, warnings) = FigureBook::parse(json);
        self.figures.models = book.models;
        warnings
    }
}

pub(super) fn style_from_key(key: &str) -> Option<Style> {
    Style::ALL.into_iter().find(|s| s.key() == key)
}

pub(super) fn bone_from_key(key: &str) -> Option<Bone> {
    let idx = BONE_NAMES.iter().position(|&n| n == key)?;
    Some(match idx {
        0 => Bone::Hips,
        1 => Bone::Torso,
        2 => Bone::Head,
        3 => Bone::ArmL,
        4 => Bone::ArmR,
        5 => Bone::ForeL,
        6 => Bone::ForeR,
        7 => Bone::ThighL,
        8 => Bone::ThighR,
        9 => Bone::ShinL,
        _ => Bone::ShinR,
    })
}

fn tile_from_key(key: &str) -> Option<u8> {
    TILE_NAMES.iter().position(|&s| s == key).map(|i| i as u8)
}

fn resolve_model(
    key: &str,
    table: &Map<String, Value>,
    visiting: &mut BTreeSet<String>,
) -> Result<FigureModel, String> {
    if !visiting.insert(key.to_owned()) {
        return Err(format!("extends 存在循环引用：{key}"));
    }
    let obj = table
        .get(key)
        .and_then(Value::as_object)
        .ok_or_else(|| "模型定义须为对象".to_string())?;
    let (mut bones, mut parts) = if let Some(ext) = obj.get("extends") {
        let base_key = ext
            .as_str()
            .ok_or_else(|| "extends 须为字符串".to_string())?;
        if !table.contains_key(base_key) {
            return Err(format!("extends 缺少基础外观 {base_key}"));
        }
        let base = resolve_model(base_key, table, visiting)?;
        (base.bones, base.parts)
    } else {
        (builtin_bones(), Vec::new())
    };
    visiting.remove(key);

    if let Some(bones_val) = obj.get("bones") {
        apply_bones(&mut bones, bones_val)?;
    }
    let parents: [Option<usize>; Bone::COUNT] = bones.map(|b| b.parent.map(|p| p as usize));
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
    Ok(FigureModel {
        bones,
        order,
        parts,
    })
}

fn apply_bones(bones: &mut [BoneSpec; Bone::COUNT], val: &Value) -> Result<(), String> {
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

fn parse_part(val: &Value, label: &str) -> Result<FigurePart, String> {
    let obj = val.as_object().ok_or_else(|| format!("{label} 须为对象"))?;
    let parent_name = obj
        .get("parent")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{label} 缺少 parent"))?;
    let bone =
        bone_from_key(parent_name).ok_or_else(|| format!("{label} 未知父骨骼 {parent_name}"))?;
    parse_part_on(obj, label, bone)
}

pub(super) fn parse_part_on(
    obj: &Map<String, Value>,
    label: &str,
    bone: Bone,
) -> Result<FigurePart, String> {
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{label} 缺少 name"))?
        .to_owned();
    let (lo, hi) = parse_box(obj, &format!("{label} ({name})"))?;
    let pivot = match obj.get("pivot") {
        Some(v) => Some(parse_vec3(v, &format!("{label} ({name}).pivot"))?),
        None => None,
    };
    let faces = parse_faces(obj, &tile_from_key, &format!("{label} ({name})"))?;
    let glow = match obj.get("glow") {
        Some(v) => v
            .as_bool()
            .ok_or_else(|| format!("{label} ({name}).glow 须为布尔值"))?,
        None => false,
    };
    let uv = parse_uv(obj.get("uv"), &format!("{label} ({name})"))?;
    Ok(FigurePart {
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
