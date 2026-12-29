//! 三轴天仪蓝图：催化熔炉的大型外形，三道环一层套一层，绕着悬空的炉心翻转。
//!
//! 造型在 `data/gyro_forge.txt`，由 `tools/gen_gyro_forge.py` 生成，不要手改。物料口、能量口、
//! 线圈和汇聚阵列沿用小型催化熔炉的方块，见 [`crate::catalyst_forge_blueprint`]；控制器是单独
//! 一种方块，因为同一种控制器只能认一张蓝图。三道环不在蓝图里，成形后由宿主建出来。

use crate::rotor::{Rotor, Turning};
use crate::star_forge_blueprint::{part as star_part, Part};
use crate::{Blueprint, Cell, PortKind, Slot};
use mw_world::boxlist;
use mw_world::{BlockId, BlockRegistry};
use std::sync::OnceLock;

/// 蓝图编号。
pub const GYRO_FORGE_ID: &str = "base:gyro_forge";
/// 控制器方块名。
pub const GYRO_FORGE_CONTROLLER: &str = "base:gyro_forge_controller";
/// 炉心相对控制器的偏移（控制器朝默认方向时）。
pub const GYRO_FORGE_CORE: [i32; 3] = [0, 67, -43];

const DATA: &str = include_str!("../data/gyro_forge.txt");

/// 三道环。外环绕竖轴，中环挂在外环左右，内环挂在中环前后，没转时两两垂直。
pub const GYRO_FORGE_TURNING: Turning = Turning {
    blueprint: GYRO_FORGE_ID,
    center: GYRO_FORGE_CORE,
    size: 92.0,
    rotors: &[
        ring("outer", None, [0.0, 1.0, 0.0], 90.0),
        ring("middle", Some(0), [1.0, 0.0, 0.0], 60.0),
        ring("inner", Some(1), [0.0, 0.0, 1.0], -36.0),
    ],
    data: include_str!("../data/gyro_forge_rotors.txt"),
    block: |key| part(key)?.0.first().copied(),
};

const fn ring(id: &'static str, parent: Option<usize>, axis: [f64; 3], lap_seconds: f64) -> Rotor {
    Rotor {
        id,
        parent,
        tilt_degrees: 0.0,
        tilt_axis: axis,
        axis,
        lap_seconds,
    }
}

/// 自己的键；其余装饰块与熔星炉同名同物。
fn part(key: &str) -> Option<Part> {
    use PortKind::*;
    Some(match key {
        "Pm" => (&["base:deco_primal_alloy_block"], None, false),
        "@coil" => (
            &["base:catalyst_forge_coil_t6", "base:catalyst_forge_coil_t7"],
            None,
            false,
        ),
        "@array" => (&["base:catalyst_converge_array"], None, true),
        "@item_in" => (&["base:catalyst_forge_item_in"], Some(ItemIn), false),
        "@item_out" => (&["base:catalyst_forge_item_out"], Some(ItemOut), false),
        "@catalyst_in" => (&["base:catalyst_forge_catalyst_in"], Some(FluidIn), false),
        "@residue_out" => (&["base:catalyst_forge_residue_out"], Some(FluidOut), false),
        "@energy_port" => (
            &[
                "base:catalyst_forge_energy_port_t6",
                "base:catalyst_forge_energy_port_t7",
            ],
            Some(Power),
            false,
        ),
        _ if key.starts_with('@') => return None,
        _ => return star_part(key),
    })
}

/// 这张蓝图用到的全部方块名，控制器在内。
pub(crate) fn block_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let keys = boxlist::keys(DATA).unwrap_or_default();
        let named = keys.into_iter().filter_map(part).flat_map(|p| p.0);
        named.copied().chain([GYRO_FORGE_CONTROLLER]).collect()
    })
}

/// 按方块查找函数建蓝图；缺任何一种方块时返回 `None`。
pub(crate) fn build_with(lookup: &dyn Fn(&str) -> Option<BlockId>) -> Option<Blueprint> {
    let still = boxlist::parse(DATA).ok()?.into_iter();
    let cells = still.filter(|cell| cell.key != "@controller").map(|cell| {
        let (names, port, optional) = part(cell.key)?;
        let ids = names.iter().map(|name| lookup(name));
        let allowed: Vec<BlockId> = ids.collect::<Option<_>>()?;
        let slot = match port {
            Some(kind) => Slot::Port {
                kind,
                allowed,
                optional,
                index: 0,
            },
            None => Slot::Shell { allowed, optional },
        };
        Some(Cell { at: cell.at, slot })
    });
    // 原地收集会沿用解析结果的整块缓冲，长住前收紧。
    let mut cells: Vec<Cell> = cells.collect::<Option<_>>()?;
    cells.shrink_to_fit();
    Some(Blueprint {
        id: GYRO_FORGE_ID.into(),
        controllers: vec![lookup(GYRO_FORGE_CONTROLLER)?],
        cells,
        telescope: None,
    })
}

/// 按方块表建蓝图；缺任何一种方块时返回 `None`，旧宿主照常运行。
pub fn gyro_forge_blueprint(registry: &dyn BlockRegistry) -> Option<Blueprint> {
    build_with(&|name| registry.lookup(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_has_one_controller_and_one_of_each_port() {
        let cells = boxlist::parse(DATA).unwrap();
        let count = |key: &str| cells.iter().filter(|c| c.key == key).count();
        let at = |key: &str| cells.iter().find(|c| c.key == key).map(|c| c.at);
        assert_eq!(at("@controller"), Some([0; 3]));
        for key in [
            "@controller",
            "@array",
            "@item_in",
            "@item_out",
            "@catalyst_in",
            "@residue_out",
            "@energy_port",
        ] {
            assert_eq!(count(key), 1, "{key}");
        }
        assert!(count("@coil") > 0);
    }
}
