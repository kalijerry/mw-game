//! 电路方块登记。通电状态是单独的方块名；外形由资源包给出。

use crate::names::{
    BUTTON, BUTTON_ON, LAMP, LAMP_ON, LEVER, LEVER_ON, PLATE, PLATE_ON, WIRE, WIRE_ON,
};
use mw_world::{BlockDef, BlockRegistry, Registry, TextureLayout};

/// 通电信号灯的发光等级。
const LAMP_LIGHT: u8 = 14;

/// 登记电路方块，已有同名的跳过。
pub fn register_blocks(reg: &mut Registry) -> Result<(), String> {
    for (off, on) in [
        (WIRE, WIRE_ON),
        (LEVER, LEVER_ON),
        (BUTTON, BUTTON_ON),
        (PLATE, PLATE_ON),
        (LAMP, LAMP_ON),
    ] {
        if reg.lookup(off).is_some() {
            continue;
        }
        let textures = reg
            .texture_slots()
            .solid(off, TextureLayout::Cube)?
            .textures;
        let lamp = off == LAMP;
        for name in [off, on] {
            let mut def = BlockDef::solid(name, textures[0]);
            def.textures = textures;
            // 灯是整格方块；线、拉杆、按钮、压力板是不挡路的小件，脚下没了就掉。
            def.solid = lamp;
            def.opaque = lamp;
            def.needs_support = !lamp;
            def.usable = matches!(off, LEVER | BUTTON);
            def.break_ms = if lamp { 500 } else { 100 };
            if name == LAMP_ON {
                def.emission = LAMP_LIGHT;
            }
            reg.register(def)?;
        }
    }
    Ok(())
}
