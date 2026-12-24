//! 库网工具在世界里的用法：线路扳手、染色器、网络检测仪、矿脉罗盘、晶体切割刀。
//!
//! 都是手持工具右键方块触发，返回要给玩家的提示。记忆卡、熵变臂、压缩炮和充能手杖
//! 的行为还没做。

use crate::survival::Survival;
use mw_player::cell_at;
use mw_vault_host::tools;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Face, Registry, World};

impl crate::game::VoxelGame {
    /// 联机：扳手不潜行右键线缆，把点到的那一面发给服务端开关。返回右键是否已有去处。
    pub(crate) fn pick_remote_cut(
        &mut self,
        target: Option<mw_player::Hit>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        let wrench = held.is_some_and(|i| i.key == tools::WRENCH);
        let Some(hit) = target.filter(|_| wrench && !self.player.body.crouching) else {
            return false;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let name = self.block(at).and_then(|id| self.registry.def(id));
        if name.and_then(|d| tools::repaint(&d.name)).is_none() {
            return false;
        }
        let body = &self.player.body;
        let eye = body.pos + glam::DVec3::Y * f64::from(body.eye_height);
        let look = self.player.look.direction() * hit.distance;
        let centre = hit.cell.as_dvec3() + 0.5;
        let face = side_of((eye - centre).as_vec3() + look);
        let face = Face::ALL.iter().position(|&f| f == face).unwrap_or(0) as u8;
        let pos = hit.cell.to_array();
        self.push_remote_use(crate::remote::RemoteCmd::CutFace { pos, face });
        true
    }
}

/// 罗盘的读数。联机也在本机读，看的是已经收到的区块。
pub(crate) fn ore_compass(registry: &Registry, world: &World, feet: glam::DVec3) -> String {
    let f = cell_at(feet);
    let ores: Vec<_> = tools::ORES
        .iter()
        .filter_map(|n| registry.lookup(n))
        .collect();
    let found = tools::nearest_ore(BlockPos::new(f.x, f.y, f.z), |p| {
        world.block(p).is_some_and(|b| ores.contains(&b))
    });
    match found {
        Some(o) => {
            let (dx, dy, dz) = (
                format!("{:+}", o[0]),
                format!("{:+}", o[1]),
                format!("{:+}", o[2]),
            );
            let dist = f64::from(o.iter().map(|v| v * v).sum::<i32>()).sqrt();
            crate::i18n::tr_args(
                "play.vault.compass.found",
                &[
                    ("dx", &dx),
                    ("dy", &dy),
                    ("dz", &dz),
                    ("dist", &dist.round().to_string()),
                ],
            )
        }
        None => {
            let radius = tools::ORE_COMPASS_RADIUS.to_string();
            crate::i18n::tr_args("play.vault.compass.none", &[("radius", &radius)])
        }
    }
}

/// 矿脉罗盘的搜索半径。
/// 点中处相对方块中心偏得最多的方向。点在连接臂的侧面时也能认出是哪一臂。
fn side_of(d: glam::Vec3) -> Face {
    let a = d.abs();
    if a.x >= a.y && a.x >= a.z {
        if d.x >= 0.0 {
            Face::PosX
        } else {
            Face::NegX
        }
    } else if a.y >= a.z {
        if d.y >= 0.0 {
            Face::PosY
        } else {
            Face::NegY
        }
    } else if d.z >= 0.0 {
        Face::PosZ
    } else {
        Face::NegZ
    }
}
