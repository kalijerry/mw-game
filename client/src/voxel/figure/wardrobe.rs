//! 按材质包的叠放顺序读取 `models/wardrobe.json`。同名造型只有校验通过才会替换下层。

mod parse;
#[cfg(test)]
mod tests;

use super::{Bone, FigureBook, FigurePart, Style};
use crate::voxel::model_json::parse_header;
use glam::{Quat, Vec3};
use serde_json::Value;
use std::sync::Arc;

/// 每层衣橱的字节上限，读文件时可多取一个字节来发现超限。
pub const MAX_WARDROBE_BYTES: usize = 1024 * 1024;
const MAX_OUTFITS: usize = 128;

/// 判断造型标识的长度与字符集是否合法，内置外观也可作为本地偏好保存。
pub fn valid_id(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id
            .bytes()
            .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

/// 一套通过校验的造型。所有穿着者共享定义，各自保管运动状态。
#[derive(Clone, Debug)]
pub struct Outfit {
    /// 显示名。
    pub name: String,
    /// 提供人体骨架和贴图槽的基础外观。
    pub style: Style,
    pub(super) replace: bool,
    pub(super) parts: Vec<(Anchor, FigurePart)>,
    pub(super) joints: Vec<Joint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Anchor {
    Body(Bone),
    Joint(usize),
}

/// 转轴与弹簧末端均为站姿下的绝对模型坐标，单位为 1/40 格。
#[derive(Clone, Debug)]
pub(super) struct Joint {
    pub(super) parent: Anchor,
    pub(super) pivot: Vec3,
    pub(super) keys: Vec<(f32, Quat)>,
    pub(super) spring: Option<Spring>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Spring {
    pub(super) tip: Vec3,
    pub(super) frequency: f32,
    pub(super) damping: f32,
    pub(super) limit: f32,
}

impl FigureBook {
    /// 添加一层自制形象，返回跳过的条目和原因。无效文件保留下层原貌。
    pub fn add_wardrobe(&mut self, json: &str) -> Vec<String> {
        if json.len() > MAX_WARDROBE_BYTES {
            return vec!["衣橱文件超过 1 MiB".into()];
        }
        let root: Value = match serde_json::from_str(json) {
            Ok(value) => value,
            Err(err) => return vec![format!("衣橱文件解析失败：{err}")],
        };
        let table = match parse_header(&root, "wardrobe.json") {
            Ok(table) => table,
            Err(err) => return vec![err],
        };
        if table.len() > MAX_OUTFITS {
            return vec![format!("一层衣橱不能超过 {MAX_OUTFITS} 套造型")];
        }

        let mut warnings = Vec::new();
        for (id, value) in table {
            if !valid_id(id) || super::pack::style_from_key(id).is_some() {
                let label: String = id.escape_debug().take(48).collect();
                warnings.push(format!("无效或保留的造型标识 {label}"));
                continue;
            }
            if self.wardrobe.len() == MAX_OUTFITS && !self.wardrobe.contains_key(id) {
                warnings.push(format!("{id}：衣橱已满，最多 {MAX_OUTFITS} 套造型"));
                continue;
            }
            match parse::outfit(value) {
                Ok(outfit) => {
                    self.wardrobe.insert(id.clone(), Arc::new(outfit));
                }
                Err(err) => warnings.push(format!("{id}：{err}")),
            }
        }
        warnings
    }

    /// 按稳定标识查找自制形象。
    pub fn outfit(&self, id: &str) -> Option<&Arc<Outfit>> {
        self.wardrobe.get(id)
    }

    /// 按稳定标识排序，列出所有加载成功的自制形象。
    pub fn outfits(&self) -> impl Iterator<Item = (&str, &Arc<Outfit>)> {
        self.wardrobe.iter().map(|(id, item)| (id.as_str(), item))
    }
}
