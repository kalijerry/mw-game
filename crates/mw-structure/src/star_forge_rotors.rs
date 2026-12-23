//! 熔星炉成形后会转的部分：炉心外的两道斜环，数据由 `tools/gen_star_forge.py` 生成。
//!
//! 挡在转动路上的静止方块也在脚本里挖掉，所以倾角要和脚本一致。

use crate::rotor::{Rotor, Turning};
use crate::star_forge_blueprint::{block_name, STAR_FORGE_CORE, STAR_FORGE_ID};

/// 熔星炉会转的部分。
pub const STAR_FORGE_TURNING: Turning = Turning {
    blueprint: STAR_FORGE_ID,
    center: STAR_FORGE_CORE,
    size: 90.0,
    rotors: &[
        Rotor {
            id: "outer",
            parent: None,
            tilt_degrees: 26.0,
            tilt_axis: [0.0, 0.0, 1.0],
            axis: [0.0, 1.0, 0.0],
            lap_seconds: -120.0,
        },
        Rotor {
            id: "inner",
            parent: None,
            tilt_degrees: 72.0,
            tilt_axis: [1.0, 0.0, 0.0],
            axis: [0.0, 1.0, 0.0],
            lap_seconds: 60.0,
        },
    ],
    data: include_str!("../data/star_forge_rotors.txt"),
    block: block_name,
};
