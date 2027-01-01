//! 漏斗可对接方块与出口朝向判定；自 `hopper.rs` 拆出以控制单文件规模。

use crate::copper::{is_copper_chest, TRAPPED_CHEST_BLOCK};
use crate::crafter::CRAFTER_BLOCK;
use crate::dock::dock;

/// 漏斗各朝向的方块名，顺序为北、东、南、西、下，与贴装族的变体一致。
pub const HOPPER_BLOCKS: [&str; 5] = [
    "base:hopper",
    "base:hopper_east",
    "base:hopper_south",
    "base:hopper_west",
    "base:hopper_floor",
];

/// 漏斗能对接的普通存储方块。抽屉柜、储罐等有自己的存取规则，不对接。
const STORES: [&str; 11] = [
    "base:chest",
    TRAPPED_CHEST_BLOCK,
    "base:chest_copper",
    "base:chest_iron",
    "base:chest_t1",
    "base:chest_t2",
    "base:chest_t3",
    "base:warehouse",
    "base:chest_display",
    "base:chest_blast",
    "base:chest_vacuum",
];

/// 方块作为搬运对象的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// 任意格可取可放（箱子、漏斗和对接口）。
    Store,
    /// 熔炉：只从输出槽取；朝下送进原料槽，横着送进燃料槽。
    Furnace,
    /// 自动合成器：按记住的配方补料（见 [`crate::crafter_room`]），取成品和放错的料。
    Crafter,
    /// 唱片机：只收单张音乐唱片，播放中禁止漏斗抽走。
    Jukebox,
}

/// 方块名对应的搬运种类；不能对接返回 `None`。
pub fn port(name: &str) -> Option<Port> {
    // 烧着的炉子换成了发光方块名，仍是同一台熔炉。
    if matches!(name, "base:furnace" | "base:blast_furnace" | "base:smoker")
        || crate::furnace_kind::FurnaceKind::is_lit_block(name)
    {
        Some(Port::Furnace)
    } else if name == CRAFTER_BLOCK {
        Some(Port::Crafter)
    } else if name == crate::jukebox::JUKEBOX_BLOCK {
        Some(Port::Jukebox)
    } else {
        let holds = STORES.contains(&name)
            || is_copper_chest(name)
            || crate::portable::is_portable_box_block(name)
            || HOPPER_BLOCKS.contains(&name)
            || crate::dispenser::is_emitter(name)
            || dock(name).is_some();
        holds.then_some(Port::Store)
    }
}

/// 漏斗出口指向的邻格偏移；不是漏斗返回 `None`。
pub fn spout(name: &str) -> Option<[i32; 3]> {
    let at = HOPPER_BLOCKS.iter().position(|n| *n == name)?;
    Some([[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0]][at])
}

/// 正上方方块是否允许漏斗吸取世界掉落物（空气、非整格或非不透明方块允许，整格不透明实心块阻挡）。
pub fn can_suck_drop_above(name: &str, full_opaque_solid: bool) -> bool {
    name == "base:air" || !full_opaque_solid
}
