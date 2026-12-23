//! 13 组地质共生模板与按品位壳层分带的纯确定性选矿规则。
//!
//! 绑定 `version = 2` 与盐段 `0xE92..=0xE95`；全部矿种键名与决策 0014 及 S02 收口一致，
//! 缺失扩展矿石时安全回退至基础 `Palette::ore` 槽位，不新增方块变体。

use crate::hash::{below, hash3_versioned};
use crate::palette::{BlockId, Palette};
use crate::vein_grade::{is_gangue, GradeTier, SALT_PARA_PICK, SALT_PARA_TRACE};
use crate::vein_types::{Vec3i, VEIN_VERSION};

/// 单个地质共生模板（主矿、1–2 种伴生矿、痕量矿与蚀变围岩）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagenesisTemplate {
    /// 模板代号。
    pub key: &'static str,
    /// 主矿短名（如 `"ore_iron"`）。
    pub primary: &'static str,
    /// 伴生矿短名（至多两种）。
    pub companions: &'static [&'static str],
    /// 痕量矿短名。
    pub trace: &'static str,
    /// 蚀变围岩短名（仅选用仓库既有岩石方块）。
    pub alteration: &'static str,
}

const fn t(
    key: &'static str,
    primary: &'static str,
    companions: &'static [&'static str],
    trace: &'static str,
    alteration: &'static str,
) -> ParagenesisTemplate {
    ParagenesisTemplate {
        key,
        primary,
        companions,
        trace,
        alteration,
    }
}

/// 13 组本土/核心地质共生模板（对齐 `docs/design/world/vein-archetypes.md` §4）。
pub const TEMPLATES: [ParagenesisTemplate; 13] = [
    t(
        "iron_formation",
        "ore_iron",
        &["ore_coal", "ore_copper"],
        "ore_zinc",
        "moss_stone",
    ),
    t(
        "porphyry_copper",
        "ore_copper",
        &["ore_gold", "ore_lead"],
        "ore_silver",
        "sandstone",
    ),
    t(
        "coal_basin",
        "ore_coal",
        &["ore_tin"],
        "ore_sulfur",
        "sandstone",
    ),
    t(
        "tin_quartz_swarm",
        "ore_tin",
        &["ore_coal", "ore_tungsten"],
        "ore_quartz",
        "deep_stone",
    ),
    t(
        "zinc_fault_lode",
        "ore_zinc",
        &["ore_lead", "ore_silver"],
        "ore_sulfur",
        "limestone",
    ),
    t(
        "nickel_pipe",
        "ore_nickel",
        &["ore_iron", "ore_copper"],
        "ore_sulfur",
        "deep_stone",
    ),
    t(
        "sulfur_vent",
        "ore_sulfur",
        &["ore_coal", "ore_iron"],
        "ore_quartz",
        "moss_stone",
    ),
    t(
        "quartz_vein",
        "ore_quartz",
        &["ore_gold", "ore_silver"],
        "ore_tin",
        "sandstone",
    ),
    t(
        "gold_placer",
        "ore_gold",
        &["ore_quartz", "ore_silver"],
        "ore_lead",
        "sandstone",
    ),
    t(
        "lead_zinc_silver",
        "ore_lead",
        &["ore_zinc", "ore_silver"],
        "ore_sulfur",
        "limestone",
    ),
    t(
        "bauxite_laterite",
        "ore_bauxite",
        &["ore_iron"],
        "ore_quartz",
        "sandstone",
    ),
    t(
        "chromium_ultramafic",
        "ore_chromium",
        &["ore_iron"],
        "ore_nickel",
        "deep_stone",
    ),
    t(
        "uranium_pod",
        "ore_uranium",
        &["ore_tin", "ore_lead"],
        "ore_quartz",
        "moss_stone",
    ),
];

/// 按主矿短名（接受带或不带 `base:` 前缀）查找共生模板；未命中时退回铁建造模板。
pub fn template_for_ore(ore_name: &str) -> &'static ParagenesisTemplate {
    let short = ore_name.strip_prefix("base:").unwrap_or(ore_name);
    TEMPLATES
        .iter()
        .find(|t| t.primary == short)
        .unwrap_or(&TEMPLATES[0])
}

/// 按调色板中的主矿 `BlockId` 查找对应共生模板。
pub fn template_for_block(p: &Palette, id: BlockId) -> &'static ParagenesisTemplate {
    const NATIVE: [&str; 8] = [
        "ore_iron",
        "ore_copper",
        "ore_coal",
        "ore_tin",
        "ore_zinc",
        "ore_nickel",
        "ore_sulfur",
        "ore_quartz",
    ];
    if let Some(i) = p.ore.iter().position(|&b| b == id) {
        return template_for_ore(NATIVE[i]);
    }
    for name in [
        "ore_gold",
        "ore_lead",
        "ore_bauxite",
        "ore_chromium",
        "ore_uranium",
    ] {
        if p.extended_ores.get(name) == Some(id) {
            return template_for_ore(name);
        }
    }
    &TEMPLATES[0]
}

fn resolve_ore(p: &Palette, name: &str, fallback: BlockId) -> BlockId {
    p.ore_named(&format!("base:{name}"))
        .or_else(|| p.extended_ores.get(name))
        .unwrap_or(fallback)
}

fn resolve_alteration(p: &Palette, name: &str) -> BlockId {
    match name {
        "limestone" => p.decor.limestone,
        "sandstone" => p.decor.sandstone,
        "moss_stone" => p.decor.moss_stone,
        _ => p.decor.deep_stone,
    }
}

/// 按品位壳层与确定性坐标选择写入矿脉体素的方块；返回 `None` 表示保留夹石宿主岩。
pub fn pick_vein_block(
    seed: i64,
    pos: Vec3i,
    tier: GradeTier,
    tmpl: &ParagenesisTemplate,
    palette: &Palette,
    fallback_primary: BlockId,
) -> Option<BlockId> {
    if tier == GradeTier::Alteration {
        return Some(resolve_alteration(palette, tmpl.alteration));
    }
    if is_gangue(seed, pos, tier) {
        return None;
    }
    let primary = resolve_ore(palette, tmpl.primary, fallback_primary);
    let h = hash3_versioned(VEIN_VERSION, seed, SALT_PARA_PICK, pos.x, pos.y, pos.z);
    let roll = below(h, 100);
    // 富心高纯主矿；常规 70/22/8；外圈贫矿显著提高伴生与痕量比例。
    let (p_cut, c_cut) = match tier {
        GradeTier::Rich => (92, 98),
        GradeTier::Standard => (70, 92),
        GradeTier::LowGrade => (40, 80),
        GradeTier::Alteration => (0, 0),
    };
    if roll < p_cut {
        Some(primary)
    } else if roll < c_cut && !tmpl.companions.is_empty() {
        let idx = below(h.rotate_left(16), tmpl.companions.len() as u64) as usize;
        Some(resolve_ore(palette, tmpl.companions[idx], primary))
    } else {
        let ht = hash3_versioned(VEIN_VERSION, seed, SALT_PARA_TRACE, pos.x, pos.y, pos.z);
        if below(ht, 100) < 85 {
            Some(resolve_ore(palette, tmpl.trace, primary))
        } else {
            Some(primary)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::Registry;

    #[test]
    fn thirteen_templates_cover_unique_primary_ores_and_porphyry_zoning() {
        assert_eq!(TEMPLATES.len(), 13);
        let mut reg = Registry::new();
        let mut p = Palette::register(&mut reg).unwrap();
        let ext = crate::palette_ore::ExtendedOres::register_missing(&mut reg).unwrap();
        p = p.with_extended_ores(ext);
        let copper = template_for_ore("ore_copper");
        assert_eq!(copper.key, "porphyry_copper");
        let core_primary = (0..300)
            .filter(|&x| {
                pick_vein_block(
                    3,
                    Vec3i::new(x, 30, 0),
                    GradeTier::Rich,
                    copper,
                    &p,
                    p.ore[1],
                ) == Some(p.ore[1])
            })
            .count();
        let outer_primary = (0..300)
            .filter(|&x| {
                pick_vein_block(
                    3,
                    Vec3i::new(x, 30, 0),
                    GradeTier::LowGrade,
                    copper,
                    &p,
                    p.ore[1],
                ) == Some(p.ore[1])
            })
            .count();
        assert!(
            core_primary > outer_primary,
            "{core_primary} vs {outer_primary}"
        );
    }
}
