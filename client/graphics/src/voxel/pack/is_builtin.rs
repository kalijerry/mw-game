//! 从 `pack` 拆出：`is_builtin`、`caps`、`builtin_top` 等。

use super::*;

pub fn has_entry_points(source: &str, tier: Tier) -> bool {
    let extra: &[&str] = if tier.shadow_map().is_some() {
        &SHADOW_ENTRY_POINTS
    } else {
        &[]
    };
    ENTRY_POINTS
        .iter()
        .chain(extra)
        .all(|e| source.contains(&format!("fn {e}")))
}

impl ShaderPack {
    /// 是不是随程序带的。
    pub fn is_builtin(&self) -> bool {
        self.builtin
    }

    /// 渲染器能为这个包做哪些事。
    pub fn caps(&self) -> Caps {
        match self.tier {
            tier if tier.layered() && self.builtin => Caps::LAYERED,
            _ => Caps::default(),
        }
    }

    pub fn builtin_top() -> Self {
        Self {
            source: BUILTIN_TOP.into(),
            tier: Tier::Top,
            origin: "内置最高档".into(),
            builtin: true,
        }
    }

    /// Built-in pack for a tier.
    pub fn builtin_for(tier: Tier) -> Self {
        match tier {
            Tier::Baseline => Self::builtin(),
            Tier::Low => Self::builtin_low(),
            Tier::Medium => Self::builtin_medium(),
            Tier::High => Self::builtin_high(),
            Tier::Top => Self::builtin_top(),
        }
    }

    /// Reads `want` from `dir`, or the baseline when that tier is missing there.
    /// 标准档和最高档的通道和着色器绑得紧，只有内置的。
    pub fn load(dir: Option<&Path>, want: Tier) -> Self {
        let Some(dir) = dir.filter(|_| !matches!(want, Tier::Medium | Tier::Top)) else {
            return Self::builtin_for(want);
        };
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let candidates = [
            match want {
                Tier::Baseline | Tier::Medium | Tier::Top => None,
                Tier::Low => Some(("voxel_low.wgsl", want)),
                Tier::High => Some(("voxel_high.wgsl", want)),
            },
            Some(("voxel.wgsl", Tier::Baseline)),
        ];
        for (name, tier) in candidates.into_iter().flatten() {
            if let Some(source) = read(name).filter(|s| has_entry_points(s, tier)) {
                return Self {
                    source,
                    tier,
                    origin: format!("{}/{name}", dir.display()),
                    builtin: false,
                };
            }
        }
        Self::builtin_for(want)
    }
}
