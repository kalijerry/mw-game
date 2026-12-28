//! 手持随身终端右键：找附近的无线接入点，当作右键了它。带着它直接右键终端则绑定并充电。
//! 手持万象仪对空右键：再开最近开过的那个终端（解没解锁、够不够得着由服务端裁定）。

use crate::game::VoxelGame;
use crate::remote::WindowAsk;
use crate::survival::Survival;
use mw_player::{FrameInput, FrameOutput as PlayerOutput};
use mw_vault_host::MAX_POINT_RADIUS;
use mw_vault_host::{distance_squared, in_reach_of_point, POCKET_ITEM, POCKET_RADIUS, POINT_BLOCK};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord};

/// 手上拿的是不是随身终端。
pub(crate) fn holds_pocket(survival: Option<&Survival>) -> bool {
    survival.is_some_and(|s| {
        let held = s.inv.held();
        held.is_some_and(|h| s.items.get(h.item).key == POCKET_ITEM)
    })
}

impl VoxelGame {
    /// 玩家够得着的接入点，近的在前。
    fn points_near(&self) -> Vec<BlockPos> {
        let Some(point) = self.registry().lookup(POINT_BLOCK) else {
            return Vec::new();
        };
        let p = self.player().body.pos;
        let feet = BlockPos::new(
            p.x.floor() as Coord,
            p.y.floor() as Coord,
            p.z.floor() as Coord,
        );
        let world = self.dim.streamer.world();
        // 先找不装增程件也够得着的；一个没有才翻到最远处，够不够由服务端按张数定。
        for radius in [i64::from(POCKET_RADIUS), MAX_POINT_RADIUS] {
            let span = radius as i32;
            let mut out = Vec::new();
            for dx in -span..=span {
                for dy in -span..=span {
                    for dz in -span..=span {
                        let at = feet.offset([dx, dy, dz]);
                        if world.block(at) == Some(point) && in_reach_of_point(at, feet, radius) {
                            out.push(at);
                        }
                    }
                }
            }
            if !out.is_empty() {
                out.sort_by_key(|&at| (distance_squared(at, feet), at.x, at.y, at.z));
                return out;
            }
        }
        Vec::new()
    }

    /// 这一帧靠带着的东西开库网：随身终端找接入点，万象仪开上次那个。
    pub(crate) fn ask_carried_vault(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        survival: Option<&Survival<'_>>,
        ask: &mut WindowAsk,
        notes: &mut Vec<String>,
    ) {
        if let Some(at) = ask.vault {
            self.utility.vault_last = Some(at);
        }
        if !input.use_pressed {
            return;
        }
        let holds_omni = survival.is_some_and(|s| {
            let held = s.inv.held();
            held.is_some_and(|h| s.items.get(h.item).key == mw_omni::ITEM)
        });
        if holds_pocket(survival) {
            self.ask_pocket(ask, notes);
        } else if holds_omni && out.target.is_none() {
            ask.vault = self.utility.vault_last;
        }
    }

    /// 联机：没有别的窗口要开时，取最近的接入点交给服务端核对（本机不知道在不在线）。
    /// 够得着的范围里一个接入点都没有时直接提示。
    fn ask_pocket(&self, ask: &mut WindowAsk, notes: &mut Vec<String>) {
        let others = [ask.chest, ask.furnace, ask.opened, ask.tank, ask.vault];
        if !ask.bench && others.iter().all(Option::is_none) {
            ask.vault = self.points_near().into_iter().next();
            if ask.vault.is_none() {
                notes.push(crate::i18n::tr("play.vault.pocket.no_point"));
            }
        }
    }
}
