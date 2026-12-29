//! 在已校验的造型副本上操作。只有进入编辑或实际修改部件时才重编预览。
use super::{personal, Catalog, Room};
use mw_scene::voxel::figure::{Bone, FigureBook, Outfit, Style, TILE_NAMES};
use mw_ui::i18n::tr;
use serde_json::{json, Value};
use std::sync::Arc;

pub(super) struct Editor {
    original: Value,
    model: Value,
    pub index: usize,
    pub drag: Option<super::drag::Bounds>,
    pub name: String,
    pub labels: Vec<String>,
    pub preview: Arc<Outfit>,
    pub error: Option<String>,
    pub selection: super::raster::Selection,
}

// 人物表可能有继承。只抄解析后的盒子，动作仍由原来的骨架驱动。
// 单件独立转轴在衣橱格式里没有等价表示，不能静默丢弃。
fn body(book: &FigureBook, style: Style) -> Option<Vec<Value>> {
    let model = book.get(style)?;
    if model.parts.len() > 128 || model.parts.iter().any(|p| p.pivot.is_some()) {
        return None;
    }
    let mut parts = Vec::with_capacity(model.parts.len());
    for p in &model.parts {
        let parent = match p.bone {
            Bone::Hips => "hips",
            Bone::Torso => "torso",
            Bone::Head => "head",
            Bone::ArmL => "arm_l",
            Bone::ArmR => "arm_r",
            Bone::ForeL => "fore_l",
            Bone::ForeR => "fore_r",
            Bone::ThighL => "thigh_l",
            Bone::ThighR => "thigh_r",
            Bone::ShinL => "shin_l",
            Bone::ShinR => "shin_r",
        };
        let mut part = json!({"name":p.name, "parent":parent, "from":p.lo, "to":p.hi});
        let [right, left, top, bottom, back, front] = p.faces.map(|i| TILE_NAMES[i as usize]);
        part["texture"] = json!(right);
        for (face, slot) in [
            ("left", left),
            ("top", top),
            ("bottom", bottom),
            ("back", back),
            ("front", front),
        ] {
            if slot != right {
                part["faces"][face] = json!(slot);
            }
        }
        if let Some(uv) = p.uv {
            part["uv"] = json!(uv);
        }
        if p.glow {
            part["glow"] = json!(true);
        }
        parts.push(part);
    }
    Some(parts)
}

fn preview(model: &Value) -> Result<Arc<Outfit>, String> {
    let mut book = FigureBook::default();
    let errors = book.add_wardrobe(&personal::encode("preview", model));
    book.outfit("preview")
        .cloned()
        .ok_or_else(|| errors.join("\n"))
}

fn part_label(i: usize, part: &Value) -> String {
    let raw: String = part["name"]
        .as_str()
        .unwrap()
        .chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect();
    let (key, side) = if let Some(name) = raw.strip_suffix("_l") {
        (name, Some("desk.fitting.part.left"))
    } else if let Some(name) = raw.strip_suffix("_r") {
        (name, Some("desk.fitting.part.right"))
    } else {
        (raw.as_str(), None)
    };
    let lookup = format!("desk.fitting.part.{key}");
    let mut label = tr(&lookup);
    if label == lookup {
        label = raw;
    } else if let Some(side) = side {
        label = mw_ui::i18n::tr_args(side, &[("name", &label)]);
    }
    format!("{} · {label}", i + 1)
}

impl Editor {
    fn new(catalog: &Catalog, id: &str) -> Result<Self, String> {
        if catalog.packs.contains_key(id) {
            return Err(tr("desk.model_pack.read_only"));
        }
        let mut model = match catalog.sources.get(id) {
            Some(source) => source.clone(),
            None => json!({"name":id, "style":id, "parts":[]}),
        };
        let mut index = 0;
        // 普通叠穿款可连人体一起编辑。超出衣橱预算的款式只开放它本来的配饰。
        if model["replace"] != true {
            let style = Style::ALL
                .into_iter()
                .find(|s| model["style"] == s.key())
                .ok_or_else(|| tr("desk.fitting.read_only"))?;
            if let Some(mut parts) = body(&catalog.book, style) {
                let extra = model["parts"].as_array().unwrap();
                if parts.len() + extra.len() <= 128 {
                    index = if extra.is_empty() {
                        parts.iter().position(|p| p["name"] == "chest").unwrap_or(0)
                    } else {
                        parts.len()
                    };
                    parts.extend_from_slice(extra);
                    model["replace"] = json!(true);
                    model["parts"] = Value::Array(parts);
                }
            }
        }
        if model["parts"].as_array().is_none_or(Vec::is_empty) {
            return Err(tr("desk.fitting.read_only"));
        }
        let preview = preview(&model)?;
        Ok(Self {
            labels: model["parts"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, part)| part_label(i, part))
                .collect(),
            original: model.clone(),
            model,
            index,
            drag: None,
            name: String::new(),
            preview,
            error: None,
            selection: Default::default(),
        })
    }

    pub fn parts(&self) -> &[Value] {
        self.model["parts"].as_array().unwrap()
    }

    pub fn part(&self) -> &Value {
        &self.parts()[self.index]
    }

    pub fn change(&mut self, part: Value) {
        if self.part() == &part {
            return;
        }
        let prev = std::mem::replace(&mut self.model["parts"][self.index], part);
        match preview(&self.model) {
            Ok(item) => {
                self.preview = item;
                self.error = None;
            }
            Err(e) => {
                self.model["parts"][self.index] = prev;
                self.error = Some(e);
            }
        }
    }

    pub fn reset(&mut self, all: bool) {
        if all {
            self.model.clone_from(&self.original);
            self.preview = preview(&self.model).expect("原始造型已校验");
            self.error = None;
        } else {
            self.change(self.original["parts"][self.index].clone());
        }
    }
}

impl Room {
    pub(super) fn edit(&mut self) -> Result<(), String> {
        self.editor = Some(Editor::new(&self.catalog, self.selected())?);
        Ok(())
    }

    pub(super) fn save_copy(&mut self) -> Result<(), String> {
        let editor = self
            .editor
            .as_ref()
            .ok_or_else(|| tr("desk.fitting.read_only"))?;
        let id = self.catalog.save(editor.model.clone(), &editor.name)?;
        self.editor = None;
        self.select(&id);
        Ok(())
    }
}
