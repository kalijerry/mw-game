//! 扩展信号元件方块登记：常亮信号块、4 档氧化铜灯、石/测重压力板、绊线钩/绊线、
//! 陷阱箱、铁门/铁活板门、振动/调谐振动传感器与共鸣晶块。
//!
//! 全部追加在注册表末尾（`register_piston_blocks` 之后），跳过已登记项，不扰动既有方块编号。

use mw_world::{
    Aabb, BlockDef, BlockRegistry, HarvestReq, Registry, StateKind, TextureLayout, ToolKind,
};

/// 常亮信号块方块全名（恒定 15 强度实心块，可被活塞推动）。
pub const SIGNAL_BLOCK: &str = "base:signal_block";
/// 陷阱箱方块全名。
pub const TRAPPED_CHEST: &str = "base:trapped_chest";
/// 共鸣晶块方块全名（与魔法包 `resonance_crystal` 物品区分开）。
pub const RESONANCE_CRYSTAL: &str = "base:signal_resonance_crystal";

/// 铜灯 4 档氧化状态的基础方块名与点亮亮度（15 / 12 / 8 / 4）。
pub const COPPER_BULB_TIERS: [(&str, u8); 4] = [
    ("base:copper_bulb", 15),
    ("base:copper_bulb_exposed", 12),
    ("base:copper_bulb_weathered", 8),
    ("base:copper_bulb_oxidized", 4),
];

/// 铁门四个状态方块全名。
pub const IRON_DOORS: [(&str, bool, bool); 4] = [
    ("base:iron_door_lower_closed", false, false),
    ("base:iron_door_upper_closed", true, false),
    ("base:iron_door_lower_open", false, true),
    ("base:iron_door_upper_open", true, true),
];

/// 铁活板门两个状态方块全名。
pub const IRON_TRAPDOORS: [(&str, bool); 2] = [
    ("base:iron_trapdoor", false),
    ("base:iron_trapdoor_open", true),
];

/// 扩展压力板种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlateKind {
    /// 石压力板（仅生物/玩家触发，输出 15）。
    Stone,
    /// 轻质测重压力板（按实体数 1:1 线性输出 0–15）。
    Light,
    /// 重质测重压力板（每 10 个实体升 1 档，上限 15）。
    Heavy,
}

impl PlateKind {
    /// 全部种类与方块短名。
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Stone, "pressure_plate_stone"),
        (Self::Light, "pressure_plate_light"),
        (Self::Heavy, "pressure_plate_heavy"),
    ];
}

/// 列出全部扩展电路件（用于 [`crate::Piece::all`]，保持 `piece.rs` 精简）。
pub(crate) fn extra_pieces() -> Vec<crate::piece::Piece> {
    use crate::piece::Piece;
    let mut out = vec![
        Piece::SignalBlock,
        Piece::TrappedChest,
        Piece::ResonanceCrystal,
    ];
    for tier in 0..COPPER_BULB_TIERS.len() as u8 {
        for lit in [false, true] {
            out.push(Piece::CopperBulb { tier, lit });
        }
    }
    for &(kind, _) in &PlateKind::ALL {
        for on in [false, true] {
            out.push(Piece::ExtraPlate { kind, on });
        }
    }
    for on in [false, true] {
        for front in 0..4 {
            out.push(Piece::TripwireHook { on, front });
        }
    }
    for on in [false, true] {
        out.push(Piece::Tripwire { on });
    }
    for &(_, upper, open) in &IRON_DOORS {
        out.push(Piece::IronDoor { upper, open });
    }
    for open in [false, true] {
        out.push(Piece::IronTrapdoor { open });
    }
    for on in [false, true] {
        out.push(Piece::VibrationSensor { on });
    }
    for on in [false, true] {
        for front in 0..4 {
            out.push(Piece::TunedVibrationSensor { on, front });
        }
    }
    out
}

/// 在注册表末尾登记本单新增的全部信号、触发器与振动方块。
pub fn register_extra_signal_blocks(reg: &mut Registry) -> Result<(), String> {
    if reg.lookup(SIGNAL_BLOCK).is_none() {
        let mut def = reg
            .texture_slots()
            .solid(SIGNAL_BLOCK, TextureLayout::Cube)?;
        def.break_ms = 500;
        def.emission = 6;
        def.emission_color = [0xff, 0x58, 0x48];
        reg.register(def)?;
    }
    for (base, light) in COPPER_BULB_TIERS {
        for lit in [false, true] {
            let name = if lit {
                format!("{base}_on")
            } else {
                base.to_owned()
            };
            if reg.lookup(&name).is_some() {
                continue;
            }
            let mut def = reg.texture_slots().solid(&name, TextureLayout::Cube)?;
            def.break_ms = 500;
            def.emission = if lit { light } else { 0 };
            def.emission_color = [0xff, 0xc2, 0x6a];
            reg.register(def)?;
        }
    }
    let plate_shape = reg.intern_shape(vec![Aabb::new([2, 0, 2], [30, 2, 30])]);
    for (_, short) in PlateKind::ALL {
        for on in [false, true] {
            let name = format!("base:{short}{}", if on { "_on" } else { "" });
            if reg.lookup(&name).is_some() {
                continue;
            }
            let mut def = reg.texture_slots().solid(&name, TextureLayout::Cube)?;
            def.solid = false;
            def.opaque = false;
            def.break_ms = 200;
            def.needs_support = true;
            def.shape = plate_shape.clone();
            reg.register(def)?;
        }
    }
    let hook_shape = reg.intern_shape(vec![Aabb::new([10, 4, 0], [22, 24, 10])]);
    for on in [false, true] {
        let name = if on {
            "base:tripwire_hook_on"
        } else {
            "base:tripwire_hook"
        };
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = reg.texture_slots().solid(name, TextureLayout::Cube)?;
        def.solid = false;
        def.opaque = false;
        def.break_ms = 150;
        def.shape = hook_shape.clone();
        reg.register_stateful(def, StateKind::Facing4)?;
    }
    let wire_shape = reg.intern_shape(vec![Aabb::new([0, 2, 14], [32, 4, 18])]);
    for on in [false, true] {
        let name = if on {
            "base:tripwire_on"
        } else {
            "base:tripwire"
        };
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = reg.texture_slots().solid(name, TextureLayout::Cube)?;
        def.solid = false;
        def.opaque = false;
        def.break_ms = 50;
        def.shape = wire_shape.clone();
        reg.register(def)?;
    }
    if reg.lookup(TRAPPED_CHEST).is_none() {
        let mut def = reg
            .texture_slots()
            .solid(TRAPPED_CHEST, TextureLayout::Faced)?;
        def.usable = true;
        def.break_ms = 900;
        reg.register(def)?;
    }
    register_iron_closures(reg)?;
    register_vibration_blocks(reg)?;
    Ok(())
}

fn register_iron_closures(reg: &mut Registry) -> Result<(), String> {
    let closed_door = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 32, 6])]);
    let open_door = reg.intern_shape(vec![Aabb::new([0, 0, 0], [6, 32, 32])]);
    for (name, upper, open) in IRON_DOORS {
        if reg.lookup(name).is_some() {
            continue;
        }
        let textures = reg
            .texture_slots()
            .solid(name, TextureLayout::Cube)?
            .textures;
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.solid = !open;
        def.opaque = false;
        def.usable = false;
        def.needs_support = !upper;
        def.break_ms = 1500;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        def.shape = if open {
            open_door.clone()
        } else {
            closed_door.clone()
        };
        reg.register(def)?;
    }
    let closed_hatch = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 6, 32])]);
    let open_hatch = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 32, 6])]);
    for (name, open) in IRON_TRAPDOORS {
        if reg.lookup(name).is_some() {
            continue;
        }
        let textures = reg
            .texture_slots()
            .solid(name, TextureLayout::Cube)?
            .textures;
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.solid = !open;
        def.opaque = false;
        def.usable = false;
        def.break_ms = 1500;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        def.shape = if open {
            open_hatch.clone()
        } else {
            closed_hatch.clone()
        };
        reg.register(def)?;
    }
    Ok(())
}

fn register_vibration_blocks(reg: &mut Registry) -> Result<(), String> {
    for on in [false, true] {
        let name = if on {
            "base:vibration_sensor_on"
        } else {
            "base:vibration_sensor"
        };
        if reg.lookup(name).is_none() {
            let mut def = reg.texture_slots().solid(name, TextureLayout::Cube)?;
            def.break_ms = 500;
            def.emission = if on { 4 } else { 0 };
            def.emission_color = [0x4c, 0xc8, 0xd8];
            reg.register(def)?;
        }
        let tuned = if on {
            "base:tuned_vibration_sensor_on"
        } else {
            "base:tuned_vibration_sensor"
        };
        if reg.lookup(tuned).is_none() {
            let mut def = reg.texture_slots().solid(tuned, TextureLayout::Cube)?;
            def.break_ms = 500;
            def.emission = if on { 4 } else { 0 };
            def.emission_color = [0x9c, 0x7c, 0xe8];
            reg.register_stateful(def, StateKind::Facing4)?;
        }
    }
    if reg.lookup(RESONANCE_CRYSTAL).is_none() {
        let mut def = reg
            .texture_slots()
            .solid(RESONANCE_CRYSTAL, TextureLayout::Cube)?;
        def.break_ms = 500;
        def.emission = 4;
        def.emission_color = [0xb8, 0x80, 0xf8];
        reg.register(def)?;
    }
    Ok(())
}
