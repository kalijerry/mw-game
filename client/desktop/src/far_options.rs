//! 远景质量配置独立于图形后端。缺少面板设置时继续尊重原有基础档开关。
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;

mod panel;
pub(crate) use panel::{draw, key, open};

const PANEL: &str = "Ctrl+F7";
const COMPARE: &str = "Ctrl+F8";
const LEVELS: [&str; 5] = ["极低", "低", "中", "高", "极高"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Options {
    pub enabled: bool,
    pub distance: u32,
    pub fine: u32,
    pub trees: u32,
    pub shadow: bool,
    pub texture: bool,
    pub caves: bool,
    pub bend: i8,
    pub overscan: u32,
    pub speed: u32,
}

impl Options {
    fn preset(i: usize) -> Self {
        let (distance, fine, trees) = [
            (768, 0, 0),
            (1536, 96, 320),
            (4096, 256, 768),
            (16384, 512, 1536),
            (0, 1536, 3072),
        ][i];
        Self {
            enabled: true,
            distance,
            fine,
            trees,
            shadow: i >= 2,
            texture: i >= 3,
            caves: i == 4,
            bend: 0,
            overscan: 15,
            speed: 50,
        }
    }

    pub fn reach(self) -> f32 {
        if self.distance == 0 {
            1e8
        } else {
            self.distance as f32
        }
    }
}

struct Panel {
    options: Options,
    binding: String,
    open: bool,
    capture: bool,
    compare: bool,
    dirty: bool,
    failed: bool,
}

impl Panel {
    fn decode(v: &Value) -> Self {
        let mut p = Options::preset(3);
        let valid = v["version"].as_u64().unwrap_or(0) <= 1;
        let mut binding = COMPARE.to_owned();
        if valid {
            let flag = |k: &str, default| v[k].as_bool().unwrap_or(default);
            let number = |k: &str, default, min, max| {
                v[k].as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .map(|n| n.clamp(min, max))
                    .unwrap_or(default)
            };
            p.enabled = flag("enabled", true);
            p.distance = number("distance", p.distance, 0, 65536);
            if p.distance > 0 {
                p.distance = p.distance.max(512);
            }
            p.fine = number("fine", p.fine, 0, 2048);
            p.trees = number("trees", p.trees, 0, 4096);
            p.shadow = flag("shadow", p.shadow);
            p.texture = flag("texture", p.texture);
            p.caves = flag("caves", p.caves);
            p.bend = v["bend"].as_i64().unwrap_or(0).clamp(-1, 1) as i8;
            p.overscan = number("overscan", p.overscan, 0, 60);
            p.speed = number("speed", p.speed, 10, 300);
            if let Some(s) = v["compare"].as_str().filter(|s| valid_key(s)) {
                binding = s.to_owned();
            }
        }
        Self {
            options: p,
            binding,
            open: false,
            capture: false,
            compare: false,
            dirty: false,
            failed: false,
        }
    }
    fn new_session(&mut self) {
        self.save();
        self.open = false;
        self.capture = false;
        self.compare = false;
    }

    fn encode(&self) -> Value {
        let p = self.options;
        json!({"version":1,"enabled":p.enabled,"distance":p.distance,"fine":p.fine,
            "trees":p.trees,"shadow":p.shadow,"texture":p.texture,"caves":p.caves,
            "bend":p.bend,"overscan":p.overscan,"speed":p.speed,"compare":self.binding})
    }
    fn load() -> Self {
        let read = || {
            let path = crate::storage::directory().ok()?.join("far-view.json");
            if fs::metadata(&path).ok()?.len() > 4096 {
                return None;
            }
            serde_json::from_slice(&fs::read(path).ok()?).ok()
        };
        Self::decode(&read().unwrap_or(Value::Null))
    }
    fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let save = || -> Option<()> {
            let root = crate::storage::directory().ok()?;
            fs::create_dir_all(&root).ok()?;
            let tmp = root.join(format!("far-view.{}.tmp", std::process::id()));
            fs::write(&tmp, self.encode().to_string()).ok()?;
            fs::rename(tmp, root.join("far-view.json")).ok()
        };
        self.failed = save().is_none();
        self.dirty = self.failed;
    }
}

fn valid_key(s: &str) -> bool {
    let key = mw_keymap::split_chord(s).3;
    !key.is_empty()
        && s.len() <= 55
        && s != PANEL
        && key != "Escape"
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+')
        && !matches!(
            key,
            "ControlLeft" | "ControlRight" | "AltLeft" | "AltRight" | "ShiftLeft" | "ShiftRight"
        )
}

thread_local! {
    static PANEL_STATE: RefCell<Panel> = RefCell::new(Panel::load());
}

/// 换存档或重新进服时保留画质和按键，结束上一局的临时对照。
pub(crate) fn new_session() {
    PANEL_STATE.with_borrow_mut(Panel::new_session);
}

/// A/B 比较只改变本次显示，重开游戏不覆盖原设置。
pub(crate) fn current() -> Options {
    PANEL_STATE.with_borrow(|s| {
        let mut p = s.options;
        p.enabled ^= s.compare;
        p
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_and_keep_overrides() {
        let p = Panel::decode(&json!({"speed":0,"trees":640,"compare":"Escape"}));
        assert_eq!(p.options.speed, 10);
        assert_eq!(p.binding, COMPARE);
        assert_eq!(p.options.trees, 640);
        assert_eq!(Panel::decode(&p.encode()).options, p.options);
        assert_eq!(Panel::decode(&Value::Null).options, Options::preset(3));
        assert_eq!(
            Panel::decode(&json!({"version":8,"enabled":false})).options,
            Options::preset(3)
        );
        assert_eq!(Options::preset(4).distance, 0);
        assert!(!Options::preset(0).caves);
    }
}
