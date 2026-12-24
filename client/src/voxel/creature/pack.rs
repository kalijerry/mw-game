//! 从材质包 `models/creatures.json` 读取生物部件表与骨骼定义。

use super::pack_parse::{apply_bones, parse_part, parse_tiles, species_from_key};
use super::pose::{builtin_bones, builtin_lie, Bone, BoneSpec, BONES, BONE_NAMES};
use super::Species;
use crate::voxel::model_json::{parse_header, topo_order};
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
    /// 腿和翅膀摆角的倍数；长腿的种类小于 1，免得交叉打滑。
    pub swing: f32,
    /// 各骨骼的父子关系与转轴点。
    pub bones: [BoneSpec; BONES],
    /// 骨骼拓扑计算顺序。
    pub(super) order: [usize; BONES],
    /// 部件列表。
    pub parts: Vec<CreaturePart>,
    /// 六张贴图的键，按 [`TILE_SLOTS`] 排；内置种类不写，用 [`Species::tile_names`]。
    pub tiles: Option<[String; 6]>,
}

/// 材质包里的生物模型覆写表；缺失或无效的种类自动回退到内置表。
#[derive(Clone, Debug, Default)]
pub struct CreatureBook {
    models: [Option<Arc<CreatureModel>>; Species::ALL.len()],
    /// 野生动物：键名和模型，按键名排序，下标即 [`Species::Wild`] 的值。
    wild: Vec<(String, Arc<CreatureModel>)>,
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
        for (key, entry) in table {
            let species = species_from_key(key);
            // 不认识的键只有自带贴图名时才算野生动物。
            if species.is_none() && entry.get("tiles").is_none() {
                warnings.push(format!("未知生物种类 {key}，已跳过"));
                continue;
            }
            let mut visiting = BTreeSet::new();
            let builtin = species.unwrap_or(Species::Wild(0));
            match resolve_model(key, builtin, table, &mut visiting) {
                Ok(model) => match species.and_then(Species::index) {
                    Some(i) => book.models[i] = Some(Arc::new(model)),
                    None => book.wild.push((key.clone(), Arc::new(model))),
                },
                Err(err) => warnings.push(format!("{key}：{err}，回退到内置模型")),
            }
        }
        book.wild.sort_by(|a, b| a.0.cmp(&b.0));
        (book, warnings)
    }

    /// 取指定种类的材质包模型；未覆写时返回 `None`。
    pub fn get(&self, species: Species) -> Option<Arc<CreatureModel>> {
        match species {
            Species::Wild(i) => self.wild.get(i as usize).map(|w| w.1.clone()),
            _ => species.index().and_then(|i| self.models[i].clone()),
        }
    }

    /// 生物种类名对应的造型：内置种类，或本包里 `base:fauna_键` 的野生动物。
    pub fn species_of(&self, kind: &str) -> Option<Species> {
        Species::of(kind).or_else(|| {
            let key = kind.strip_prefix("base:fauna_")?;
            let i = self.wild.binary_search_by(|w| w.0.as_str().cmp(key)).ok()?;
            u16::try_from(i).ok().map(Species::Wild)
        })
    }

    /// 已有覆写的种类数量。
    pub fn len(&self) -> usize {
        self.models.iter().filter(|m| m.is_some()).count() + self.wild.len()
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
    let tiles = obj.get("tiles").map(parse_tiles).transpose()?;
    let swing = obj.get("swing").and_then(Value::as_f64);
    let swing = swing
        .filter(|n| (0.0..=1.0).contains(n))
        .map_or(1.0, |n| n as f32);
    Ok(CreatureModel {
        lie_drop,
        swing,
        bones,
        order,
        parts,
        tiles,
    })
}
