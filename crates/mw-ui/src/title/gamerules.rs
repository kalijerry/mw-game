//! 新建世界页使用的游戏规则配置集合。
//!
//! 与运行时的 `mw_cheats::Gamerules` 解耦，避免 `mw-ui` 引入额外依赖；
//! 桌面宿主建档时通过 `encode_text()` 交由权威侧统一解析与校验。

mod specs;

pub use specs::GAMERULE_SPECS;

/// 建档面板的游戏规则分组。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameruleGroup {
    #[default]
    Survival,
    World,
    Drops,
    Damage,
    Interface,
}

impl GameruleGroup {
    /// 界面展示顺序。
    pub const ALL: [Self; 5] = [
        Self::Survival,
        Self::World,
        Self::Drops,
        Self::Damage,
        Self::Interface,
    ];

    /// 本地化标签键。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Survival => "ui.title.gamerules.group.survival",
            Self::World => "ui.title.gamerules.group.world",
            Self::Drops => "ui.title.gamerules.group.drops",
            Self::Damage => "ui.title.gamerules.group.damage",
            Self::Interface => "ui.title.gamerules.group.interface",
        }
    }
}

/// 单条规则的界面类型与取值范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameruleKind {
    Bool(bool),
    Int { default: u32, min: u32, max: u32 },
}

/// 单条规则的当前值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameruleValue {
    Bool(bool),
    Int(u32),
}

impl GameruleValue {
    pub fn as_bool(self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(b),
            Self::Int(_) => None,
        }
    }

    pub fn as_int(self) -> Option<u32> {
        match self {
            Self::Int(n) => Some(n),
            Self::Bool(_) => None,
        }
    }

    pub fn format(self) -> String {
        match self {
            Self::Bool(b) => if b { "true" } else { "false" }.to_owned(),
            Self::Int(n) => n.to_string(),
        }
    }
}

/// 单条规则的静态元数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameruleSpec {
    pub name: &'static str,
    pub group: GameruleGroup,
    pub kind: GameruleKind,
    pub label_key: &'static str,
}

impl GameruleSpec {
    pub const fn default_value(self) -> GameruleValue {
        match self.kind {
            GameruleKind::Bool(b) => GameruleValue::Bool(b),
            GameruleKind::Int { default, .. } => GameruleValue::Int(default),
        }
    }
}

/// 新建世界选择的全部规则值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameruleSelection {
    values: [GameruleValue; 30],
}

impl Default for GameruleSelection {
    fn default() -> Self {
        let mut values = [GameruleValue::Bool(false); 30];
        for (idx, spec) in GAMERULE_SPECS.iter().enumerate() {
            values[idx] = spec.default_value();
        }
        Self { values }
    }
}

impl GameruleSelection {
    /// 按索引读取当前值。
    pub fn value_at(&self, index: usize) -> Option<GameruleValue> {
        self.values.get(index).copied()
    }

    /// 按规则名读取当前值。
    pub fn get(&self, name: &str) -> Option<GameruleValue> {
        let idx = GAMERULE_SPECS.iter().position(|s| s.name == name)?;
        self.value_at(idx)
    }

    /// 切换布尔规则；整数规则忽略。
    pub fn toggle(&mut self, index: usize) -> Option<bool> {
        let spec = GAMERULE_SPECS.get(index)?;
        if matches!(spec.kind, GameruleKind::Bool(_)) {
            let next = !self.values[index].as_bool().unwrap_or(false);
            self.values[index] = GameruleValue::Bool(next);
            return Some(next);
        }
        None
    }

    /// 按步长调整整数规则并钳制在合法值域内；布尔规则忽略。
    pub fn step_int(&mut self, index: usize, delta: i32) -> Option<u32> {
        let spec = GAMERULE_SPECS.get(index)?;
        let GameruleKind::Int { min, max, .. } = spec.kind else {
            return None;
        };
        let cur = self.values[index].as_int().unwrap_or(min) as i64;
        let next = (cur + i64::from(delta)).clamp(i64::from(min), i64::from(max)) as u32;
        self.values[index] = GameruleValue::Int(next);
        Some(next)
    }

    /// 枚举某个分组中的 `(全局索引, 规则元数据)`。
    pub fn group_indices(group: GameruleGroup) -> Vec<(usize, GameruleSpec)> {
        GAMERULE_SPECS
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, s)| s.group == group)
            .collect()
    }

    /// 编码为与 `mw_cheats::Gamerules::decode_text` 兼容的文本。
    pub fn encode_text(&self) -> String {
        let mut out = String::from("mw-gamerules v1");
        for (idx, spec) in GAMERULE_SPECS.iter().enumerate() {
            out.push('\n');
            out.push_str(spec.name);
            out.push('=');
            out.push_str(&self.values[idx].format());
        }
        out
    }

    /// 是否仍与全部默认值一致。
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
