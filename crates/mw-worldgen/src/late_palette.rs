//! 后期地形与溶洞的 17 个基础方块登记。
//!
//! 所有方块一律追加在既有基础调色板（含熔岩、远外域与积雪层）之后，
//! 保持稳定旧前缀编号零扰动；顺序与 `mw-mod-worldext` 中的 `LATE` 地形前缀一致。

use crate::late_terrain::LateBlocks;
use crate::palette::{solid, Adder, Kind, Shape};
use mw_world::{Registry, UNBREAKABLE};

/// 向注册表登记 17 个后期地形与溶洞方块，返回 [`LateBlocks`] 句柄。
pub(crate) fn register_late(reg: &mut Registry, adder: &mut Adder) -> Result<LateBlocks, String> {
    let plant = |sway: bool, light: Option<(u8, [u8; 3])>, break_ms: u32| Kind {
        shape: Shape::Plant,
        break_ms,
        sway,
        light,
        top_bottom: false,
    };
    let sea = Kind {
        shape: Shape::Sea,
        break_ms: 0,
        sway: true,
        light: None,
        top_bottom: false,
    };
    let cutout = |break_ms: u32, light: Option<(u8, [u8; 3])>| Kind {
        shape: Shape::Cutout,
        break_ms,
        sway: false,
        light,
        top_bottom: false,
    };

    let hardpan = adder.add(reg, "hardpan", solid(900))?;
    let mud = adder.add(reg, "mud", solid(450))?;
    let crag = adder.add(reg, "crag_rock", solid(1800))?;
    let banded = adder.add(reg, "stone_banded", solid(1600))?;
    let cattail = adder.add(reg, "flora_cattail", plant(true, None, 0))?;
    let kelp = adder.add(reg, "flora_kelp", sea)?;
    let leaf_pile = adder.add(reg, "flora_leaf_pile", plant(false, None, 0))?;
    let water_lily = adder.add(reg, "flora_water_lily", plant(true, None, 0))?;
    let water_weed = adder.add(reg, "flora_water_weed", sea)?;
    let stalagmite = adder.add(reg, "stalagmite", cutout(1200, None))?;
    let stalactite = adder.add(reg, "stalactite", cutout(1200, None))?;
    let cave_moss = adder.add(
        reg,
        "cave_moss",
        Kind {
            light: Some((2, [0x6A, 0xC8, 0x78])),
            ..solid(500)
        },
    )?;
    let glow_mushroom = adder.add(
        reg,
        "glow_mushroom",
        plant(false, Some((4, [0x78, 0xE8, 0xD8])), 100),
    )?;
    let cave_crystal = adder.add(
        reg,
        "cave_crystal",
        cutout(1400, Some((6, [0x88, 0xDC, 0xFF]))),
    )?;
    let boulder = adder.add(reg, "landmark_boulder", solid(UNBREAKABLE))?;
    let spire = adder.add(reg, "landmark_spire", solid(UNBREAKABLE))?;
    let arch = adder.add(reg, "landmark_arch", solid(UNBREAKABLE))?;

    Ok(LateBlocks {
        mud,
        hardpan,
        crag,
        banded,
        cattail,
        kelp,
        leaf_pile,
        water_lily,
        water_weed,
        stalagmite,
        stalactite,
        cave_moss,
        glow_mushroom,
        cave_crystal,
        boulder,
        spire,
        arch,
    })
}
