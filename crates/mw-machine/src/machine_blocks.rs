//! Registry entries for the non-terrain blocks of the default pack: machines,
//! connectors and furniture. Names match `assets/packs/default/blocks.json`, so the
//! renderer finds each block's look by name. Texture slots are logical numbers,
//! one per distinct face look.

use mw_sandbox::blocks::{BUILDING, FURNITURE};
use mw_world::TextureLayout as Look;
use mw_world::{Aabb, BlockId, Registry, StateKind};

struct Spec {
    name: &'static str,
    look: Look,
    solid: bool,
    opaque: bool,
    usable: bool,
}

const fn spec(name: &'static str, look: Look, solid: bool, opaque: bool, usable: bool) -> Spec {
    Spec {
        name,
        look,
        solid,
        opaque,
        usable,
    }
}

const CONNECTORS: &[Spec] = &[
    // Thin connectors: selectable and solid to the player, never hiding neighbours.
    spec("wire", Look::Cube, true, false, false),
    spec("cable", Look::Cube, true, false, false),
    // Tiered cables share the plain cable's look until the pack gives them their own.
    spec("cable_t1", Look::Cube, true, false, false),
    spec("cable_t2", Look::Cube, true, false, false),
    spec("cable_t3", Look::Cube, true, false, false),
    spec("cable_t4", Look::Cube, true, false, false),
    spec("cable_t5", Look::Cube, true, false, false),
    spec("cable_t6", Look::Cube, true, false, false),
    spec("cable_t7", Look::Cube, true, false, false),
    spec("cable_t0", Look::Cube, true, false, false),
    spec("pipe", Look::Cube, true, false, false),
    spec("fluid_pipe", Look::Cube, true, false, false),
    spec("drive_shaft", Look::Cube, true, false, false),
    spec("gearbox", Look::Cube, true, false, false),
    spec("pipe_t0", Look::Cube, true, false, false),
    spec("pipe_t1", Look::Cube, true, false, false),
    spec("pipe_t2", Look::Cube, true, false, false),
    spec("pipe_t3", Look::Cube, true, false, false),
    spec("pipe_t4", Look::Cube, true, false, false),
    spec("pipe_t5", Look::Cube, true, false, false),
    spec("pipe_t6", Look::Cube, true, false, false),
    spec("pipe_t7", Look::Cube, true, false, false),
    spec("fluid_pipe_t0", Look::Cube, true, false, false),
    spec("fluid_pipe_t1", Look::Cube, true, false, false),
    spec("fluid_pipe_t2", Look::Cube, true, false, false),
    spec("fluid_pipe_t3", Look::Cube, true, false, false),
    spec("fluid_pipe_t4", Look::Cube, true, false, false),
    spec("fluid_pipe_t5", Look::Cube, true, false, false),
    spec("fluid_pipe_t6", Look::Cube, true, false, false),
    spec("fluid_pipe_t7", Look::Cube, true, false, false),
];

const DEVICES: &[Spec] = &[
    spec("chest_copper", Look::Faced, true, true, true),
    spec("chest_iron", Look::Faced, true, true, true),
    spec("generator", Look::Faced, true, true, true),
    spec("press", Look::Faced, true, true, true),
    spec("crusher", Look::Faced, true, true, true),
    spec("lathe_t1", Look::Faced, true, true, true),
    spec("wire_drawer_t1", Look::Faced, true, true, true),
    spec("former_t1", Look::Faced, true, true, true),
    spec("assembler", Look::Faced, true, true, true),
    spec("warehouse", Look::Faced, true, true, true),
    spec("solar_panel_t1", Look::Capped, true, false, false),
    spec("water_pump_t1", Look::Faced, true, true, true),
    spec("electrolyzer_t1", Look::Faced, true, true, true),
    spec("still_t1", Look::Faced, true, true, true),
    spec("fractionator_t2", Look::Faced, true, true, true),
    spec("fractionator_t3", Look::Faced, true, true, true),
    spec("cooling_rack", Look::Faced, true, true, true),
    spec("cooler_t2", Look::Faced, true, true, true),
    spec("smelting_furnace_t1", Look::Faced, true, true, true),
    spec("tank", Look::Capped, true, true, true),
    spec("battery", Look::Capped, true, true, true),
];

/// Conveyor belt, mechanical arm, quarry and cobble maker, four ways each, with their height in
/// half sixteenths. Registered after everything else in this list.
const CONVEYORS: &[(&str, u8)] = &[
    ("conveyor", 14),
    ("robot_arm", 32),
    ("quarry", 32),
    ("cobble_maker", 32),
];
/// 矿井井口旁的设备：扇风机、水泵、提升机，整格、不分朝向，登记在最后。
const MINE_GEAR: &[Spec] = &[
    spec("mine_fan", Look::Faced, true, true, false),
    spec("mine_pump", Look::Faced, true, true, false),
    spec("mine_hoist", Look::Faced, true, true, false),
    spec("mine_crusher", Look::Faced, true, true, false),
    spec("mine_probe", Look::Faced, true, true, false),
];
const WAYS: [&str; 4] = ["", ":east", ":south", ":west"];

/// 齿轮传动方块，登记在最后以保持已有方块编号不变。
/// `gear_shaft`、`gear_small`、`gear_large` 各带 Y（默认）、X、Z 三个轴向变体；
/// `gear_corner` 默认为 `+X/+Y`，其余 11 个正交面组合各占一个方块。
const GEAR_TRAIN: &[Spec] = &[
    spec("gear_shaft", Look::Cube, true, false, false),
    spec("gear_small", Look::Cube, true, false, false),
    spec("gear_large", Look::Cube, true, false, false),
    spec("gear_corner", Look::Cube, true, false, false),
    spec("gear_corner_nx_ny", Look::Cube, true, false, false),
    spec("gear_corner_nx_py", Look::Cube, true, false, false),
    spec("gear_corner_nx_nz", Look::Cube, true, false, false),
    spec("gear_corner_nx_pz", Look::Cube, true, false, false),
    spec("gear_corner_px_ny", Look::Cube, true, false, false),
    spec("gear_corner_px_nz", Look::Cube, true, false, false),
    spec("gear_corner_px_pz", Look::Cube, true, false, false),
    spec("gear_corner_ny_nz", Look::Cube, true, false, false),
    spec("gear_corner_ny_pz", Look::Cube, true, false, false),
    spec("gear_corner_py_nz", Look::Cube, true, false, false),
    spec("gear_corner_py_pz", Look::Cube, true, false, false),
];

/// Blocks that glow: name, light level and colour. Matches the `light` entries of
/// the default pack, which the tests check. Everything else gives off no light.
const POWER_GLOW: &[(&str, u8, [u8; 3])] = &[
    ("generator", 5, [0xff, 0xb2, 0x5a]),
    ("battery", 2, [0xff, 0xb2, 0x5a]),
];

const DEVICE_GLOW: &[(&str, u8, [u8; 3])] = &[
    ("press", 4, [0x5a, 0xd8, 0xe8]),
    ("crusher", 4, [0x5a, 0xd8, 0xe8]),
    ("assembler", 4, [0x5a, 0xd8, 0xe8]),
    ("lathe_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("wire_drawer_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("former_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("warehouse", 3, [0xa6, 0x8c, 0xf4]),
    ("water_pump_t1", 3, [0x5a, 0xd8, 0xc8]),
    ("electrolyzer_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("still_t1", 4, [0xff, 0xb2, 0x5a]),
    ("fractionator_t2", 4, [0xff, 0xb2, 0x5a]),
    ("fractionator_t3", 4, [0xff, 0xb2, 0x5a]),
    ("cooling_rack", 2, [0x5a, 0xd8, 0xe8]),
    ("cooler_t2", 3, [0x82, 0xd2, 0xd4]),
    ("smelting_furnace_t1", 7, [0xff, 0x9a, 0x4a]),
];

/// Whether `name` (`base:` prefix, any facing) is one of the factory devices.
pub fn is_device_block(name: &str) -> bool {
    let short = name.strip_prefix("base:").unwrap_or(name);
    let short = short.split(':').next().unwrap_or(short);
    DEVICES.iter().any(|s| s.name == short)
}

/// Names registered by [`register_machine_blocks`], in order.
pub fn machine_block_names() -> impl Iterator<Item = String> {
    BUILDING
        .names()
        .chain(CONNECTORS.iter().map(|s| format!("base:{}", s.name)))
        .chain(FURNITURE.names())
        .chain(DEVICES.iter().map(|s| format!("base:{}", s.name)))
        .chain(
            CONVEYORS
                .iter()
                .flat_map(|&(name, _)| WAYS.map(|way| format!("base:{name}{way}"))),
        )
        .chain(MINE_GEAR.iter().map(|s| format!("base:{}", s.name)))
        .chain(GEAR_TRAIN.iter().map(|s| format!("base:{}", s.name)))
}

/// `(name, level, colour)` of every glowing block, names with the `base:` prefix.
pub fn machine_block_glow() -> impl Iterator<Item = (String, u8, [u8; 3])> {
    let named =
        |&(name, level, color): &(&str, u8, [u8; 3])| (format!("base:{name}"), level, color);
    BUILDING
        .glow()
        .chain(POWER_GLOW.iter().map(named))
        .chain(FURNITURE.glow())
        .chain(DEVICE_GLOW.iter().map(named))
}

/// Register the machine, connector and furniture blocks. Call after the terrain
/// palette so slots continue where it stopped. Fails on a duplicate name.
pub fn register_machine_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    // 旧世界里两组基础方块之间穿插了连接件。保留原始编号和纹理顺序。
    let mut ids = BUILDING.register(reg)?;
    register_group(reg, CONNECTORS, &mut ids)?;
    ids.extend(FURNITURE.register(reg)?);
    register_group(reg, DEVICES, &mut ids)?;
    register_conveyors(reg, &mut ids)?;
    register_group(reg, MINE_GEAR, &mut ids)?;
    register_group(reg, GEAR_TRAIN, &mut ids)?;
    Ok(ids)
}

fn register_conveyors(reg: &mut Registry, ids: &mut Vec<BlockId>) -> Result<(), String> {
    let mut slots = reg.texture_slots();
    for &(name, height) in CONVEYORS {
        let mut def = slots.solid(&format!("base:{name}"), Look::Cube)?;
        def.opaque = false;
        if height < 32 {
            def.shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, height, 32])]);
        }
        let first = reg.register_stateful(def, StateKind::Facing4)?;
        ids.extend((0..WAYS.len() as u32).map(|i| BlockId(first.0 + i)));
    }
    Ok(())
}

fn register_group(
    reg: &mut Registry,
    group: &[Spec],
    ids: &mut Vec<BlockId>,
) -> Result<(), String> {
    let mut slots = reg.texture_slots();
    for s in group {
        let mut def = slots.solid(&format!("base:{}", s.name), s.look)?;
        (def.solid, def.opaque, def.usable) = (s.solid, s.opaque, s.usable);
        if let Some(&(_, level, color)) =
            POWER_GLOW.iter().chain(DEVICE_GLOW).find(|g| g.0 == s.name)
        {
            (def.emission, def.emission_color) = (level, color);
        }
        // 轴向传动件有方向：沿 y（默认）、x、z 三种。
        if matches!(
            s.name,
            "drive_shaft" | "gear_shaft" | "gear_small" | "gear_large"
        ) {
            let first = reg.register_stateful(def, StateKind::Axis)?;
            ids.extend((0..3).map(|i| BlockId(first.0 + i)));
            continue;
        }
        ids.push(crate::machine_bodies::register_machine(reg, def)?);
    }
    Ok(())
}
