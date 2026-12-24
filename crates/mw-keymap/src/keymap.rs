//! 动作登记表加玩家的改键。

use crate::scenes::Rules;
use crate::Scene;
use std::collections::BTreeMap;

/// 一个可以绑键的动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDef {
    /// `命名空间:名称`，改键按它保存。
    pub id: String,
    /// 显示名称：本地化键名，或现成的文字。
    pub name: String,
    /// 适用场景。
    pub scene: Scene,
    /// 建议按键；空串表示默认不绑。
    pub suggested: String,
}

/// 登记失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterError {
    /// id 不是 `命名空间:名称`。
    BadId(String),
    /// id 已经登记过。
    Duplicate(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    def: ActionDef,
    builtin: bool,
}

/// 动作登记表与当前键位。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keymap {
    entries: Vec<Entry>,
    /// 玩家改过的键；空串表示玩家主动解绑。没登记的 id 原样保留，扩展装回来还在。
    overrides: BTreeMap<String, String>,
    pub(crate) rules: Rules,
}

impl Keymap {
    fn add(&mut self, def: ActionDef, builtin: bool) -> Result<(), RegisterError> {
        match def.id.split_once(':') {
            Some((ns, name)) if !ns.is_empty() && !name.is_empty() => {}
            _ => return Err(RegisterError::BadId(def.id)),
        }
        if self.action(&def.id).is_some() {
            return Err(RegisterError::Duplicate(def.id));
        }
        self.entries.push(Entry { def, builtin });
        Ok(())
    }

    /// 底座登记自带动作：建议键即默认键。
    pub fn add_builtin(&mut self, def: ActionDef) -> Result<(), RegisterError> {
        self.add(def, true)
    }

    /// 扩展登记动作：建议键已被占用时默认不绑。
    pub fn register(&mut self, def: ActionDef) -> Result<(), RegisterError> {
        self.add(def, false)
    }

    /// 按登记顺序列出动作。
    pub fn actions(&self) -> impl Iterator<Item = &ActionDef> {
        self.entries.iter().map(|e| &e.def)
    }

    /// 按 id 找动作。
    pub fn action(&self, id: &str) -> Option<&ActionDef> {
        self.actions().find(|a| a.id == id)
    }

    /// 动作当前的键；没绑返回空串。
    pub fn binding(&self, id: &str) -> &str {
        if let Some(k) = self.overrides.get(id) {
            return k;
        }
        match self.entries.iter().find(|e| e.def.id == id) {
            Some(e) if e.builtin || self.suggestion_free(e) => &e.def.suggested,
            _ => "",
        }
    }

    /// 扩展的建议键是否没人用：自带动作的默认键、玩家改过的键、更早登记的扩展都优先。
    fn suggestion_free(&self, me: &Entry) -> bool {
        let want = me.def.suggested.as_str();
        if Self::is_fixed(want) {
            return false;
        }
        let mut earlier = true;
        for other in &self.entries {
            if other.def.id == me.def.id {
                earlier = false;
                continue;
            }
            if !other.def.scene.clashes(&me.def.scene) {
                continue;
            }
            let held = match self.overrides.get(&other.def.id) {
                Some(k) => k == want,
                None => {
                    other.def.suggested == want
                        && (other.builtin || (earlier && self.suggestion_free(other)))
                }
            };
            if held {
                return false;
            }
        }
        true
    }

    /// 把键绑给动作。允许撞键，撞了由 [`Self::conflicts`] 报出来。
    /// 写死的键（[`Self::is_fixed`]）绑不上：这时什么也不改，返回 `false`。
    pub fn bind(&mut self, id: &str, chord: &str) -> bool {
        if Self::is_fixed(chord) {
            return false;
        }
        self.overrides.insert(id.to_string(), chord.to_string());
        true
    }

    /// 解绑。
    pub fn unbind(&mut self, id: &str) {
        self.bind(id, "");
    }

    /// 单个动作恢复默认。
    pub fn reset(&mut self, id: &str) {
        self.overrides.remove(id);
    }

    /// 全部恢复默认。
    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }

    /// 玩家改过的键，用于存盘和导出方案。
    pub fn overrides(&self) -> &BTreeMap<String, String> {
        &self.overrides
    }

    /// 整体换上一套改键（读设置、导入方案）。
    pub fn set_overrides(&mut self, overrides: BTreeMap<String, String>) {
        self.overrides = overrides;
    }

    /// 写死、谁也改绑不了的键：只有 Esc，绑走了就回不到菜单。
    pub fn is_fixed(chord: &str) -> bool {
        chord == "Escape"
    }

    /// 按场景优先级找动作：玩家改过键的先认；其次 `scenes` 靠前的层，同层先登记的先认。
    pub fn lookup(&self, chord: &str, scenes: &[Scene]) -> Option<&ActionDef> {
        let layers = scenes
            .iter()
            .flat_map(|s| self.actions().filter(move |a| a.scene == *s));
        self.pick(chord, layers)
    }

    /// 从按优先级排好的动作里挑绑着 `chord` 的：玩家自己绑的压过别人的默认键。
    pub(crate) fn pick<'a>(
        &'a self,
        chord: &str,
        ordered: impl Iterator<Item = &'a ActionDef>,
    ) -> Option<&'a ActionDef> {
        let mut default = None;
        for a in ordered.filter(|a| !chord.is_empty() && self.binding(&a.id) == chord) {
            if self.overrides.contains_key(&a.id) {
                return Some(a);
            }
            default = default.or(Some(a));
        }
        default
    }

    /// 这个动作用的是默认键，而玩家把同一个键绑给了会撞上它的动作：它应当让开。
    /// 只是被放行到别的场景的动作，不在自己原本的场景里让开。
    pub fn yields(&self, id: &str) -> bool {
        let Some(me) = self.action(id) else {
            return false;
        };
        !self.overrides.contains_key(id)
            && self
                .conflicts(id)
                .iter()
                .any(|a| a.scene.clashes(&me.scene) && self.overrides.contains_key(&a.id))
    }

    /// 与这个动作抢同一个键的其他动作。
    ///
    /// 场景层的默认键盖住全局默认键是设计内的覆盖，不算；有一方是玩家绑的才报。
    /// 放行进本场景的动作（例如开车时仍能切视角）也算撞键，避免载具键悄悄盖掉它。
    pub fn conflicts(&self, id: &str) -> Vec<&ActionDef> {
        let Some(me) = self.action(id) else {
            return Vec::new();
        };
        let key = self.binding(id);
        self.actions()
            .filter(|a| a.id != id && !key.is_empty() && self.binding(&a.id) == key)
            .filter(|a| {
                a.scene == me.scene
                    || self.is_shared_in(&a.id, &me.scene)
                    || self.is_shared_in(&me.id, &a.scene)
                    || (a.scene.clashes(&me.scene)
                        && (self.overrides.contains_key(id) || self.overrides.contains_key(&a.id)))
            })
            .collect()
    }
}
