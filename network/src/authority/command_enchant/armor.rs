//! 服务端的盔甲铭刻：踏霜与踏岩的临时凝结、不稳定诅咒的停用状态、疾步下的限速。
//!
//! 凝结哪些格与单机同一份（`mw_actions::enchant::stride_cells`）。移动速度和跳跃由客户端施加。

use crate::authority::block_table::reference;
use crate::authority::hand_use::campfire::{block_at, terrain};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use anyhow::Result;
use mw_actions::enchant::{stride_blocks, stride_cells};
use mw_coord::Coord;
use mw_items::enchant::{TempBlockTracker, TEMP_BLOCK_TTL_MS};
use mw_mod_player::Mode;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockRegistry};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;

/// 饿着肚子时的水平限速（格/秒）。
const HUNGRY_CAP: f32 = 5.8;

/// 盔甲铭刻的运行期状态，不落盘。
#[derive(Default)]
pub(in crate::authority) struct ArmorHost {
    /// 被不稳定诅咒停用的护甲槽。
    suspended: BTreeMap<u64, [bool; 4]>,
    /// 各维度里等着还原的临时方块。
    temp: Vec<(DimensionId, TempBlockTracker)>,
    /// 反震护盾和荆棘甲壳的冷却。
    pub(super) runtime: BTreeMap<u64, mw_items::enchant::ArmorRuntimeState>,
}

impl AuthorityState {
    /// `player` 此刻被不稳定诅咒停用的护甲槽。
    pub(in crate::authority) fn suspended_armor(&self, player: PlayerId) -> [bool; 4] {
        let kept = self.life.armor_ench.suspended.get(&player.0);
        kept.copied().unwrap_or_default()
    }

    /// 饿着肚子时的限速；疾步照样按比例加快。
    pub(in crate::authority) fn hungry_cap(&self, player: PlayerId) -> f32 {
        let permille = self.players.state.core(player.0).map_or(0, |c| {
            let reg = self.players.registry();
            let worn = self.suspended_armor(player);
            c.active()
                .armor_enchant_summary(reg, worn)
                .move_speed_permille
        });
        HUNGRY_CAP * (1_000 + permille).max(100) as f32 / 1_000.
    }

    /// 每拍一次：到时的临时方块变回去，再按各玩家脚下凝结新的。
    pub(in crate::authority) fn step_armor_enchants(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        self.thaw(now, false)?;
        let online: Vec<PlayerId> = self.presence.ids().collect();
        for id in online {
            let Some(core) = self.players.state.core(id.0) else {
                continue;
            };
            let reg = self.players.registry();
            let ench = core
                .active()
                .armor_enchant_summary(reg, self.suspended_armor(id));
            let survival = core.mode != Mode::Creative;
            let held = std::array::from_fn(|i| ench.has_unstable[i] && !ench.active[i]);
            self.life.armor_ench.suspended.insert(id.0, held);
            let Some(pose) = self.player_pose(id) else {
                continue;
            };
            let radii = (ench.frost_radius, ench.magma_radius);
            let still = pose.crouching || pose.aboard.is_some() || self.allowance(id).fly;
            if radii == (0, 0) || !survival || still {
                continue;
            }
            let dim = self.route.dims.current(id).dim.clone();
            let feet = pose.feet.map(|c| c.floor() as Coord);
            self.in_dim(&dim, |st| st.freeze(&dim, feet, radii, now))??;
        }
        Ok(())
    }

    fn freeze(
        &mut self,
        dim: &DimensionId,
        feet: [Coord; 3],
        (frost, magma): (u8, u8),
        now: u64,
    ) -> Result<()> {
        let reg = reference()?;
        let snap = terrain(self)?;
        let fluid = |at| {
            let name = self
                .catalog
                .block_names
                .get(block_at(snap, at)?.0 as usize)?;
            reg.fluid_class(reg.lookup(name)?)
        };
        let mut sets = Vec::new();
        let mut was = Vec::new();
        for (at, class) in stride_cells(feet, frost, magma, fluid) {
            let new = stride_blocks(class)
                .iter()
                .find_map(|want| self.catalog.block_names.iter().position(|n| n == want));
            if let (Some(new), Some(old)) = (new, block_at(snap, at)) {
                sets.push((at, BlockId(new as u32)));
                was.push(old);
            }
        }
        if sets.is_empty() || !self.land_bulk(&group(&sets))? {
            return Ok(());
        }
        let temp = &mut self.life.armor_ench.temp;
        let i = temp.iter().position(|(d, _)| d == dim).unwrap_or_else(|| {
            temp.push((dim.clone(), TempBlockTracker::default()));
            temp.len() - 1
        });
        for ((at, new), old) in sets.into_iter().zip(was) {
            let at = at.map(i64::from);
            temp[i].1.place(at, old.0, new.0, now, TEMP_BLOCK_TTL_MS);
        }
        Ok(())
    }

    /// 篝火颜色和铭刻的临时方块立刻变回去。写存档前调用。
    pub(in crate::authority) fn settle_temporary(&mut self) -> Result<()> {
        self.settle_campfires()?;
        self.thaw(self.world.now_ms(), true)
    }

    fn thaw(&mut self, now: u64, all: bool) -> Result<()> {
        let mut temp = std::mem::take(&mut self.life.armor_ench.temp);
        for (dim, tracker) in &mut temp {
            let due = tracker.drain_expired(if all { u64::MAX } else { now });
            if due.is_empty() {
                continue;
            }
            self.in_dim(dim, |st| {
                let mut back = Vec::new();
                for e in due {
                    let at = e.pos.map(|v| v as Coord);
                    match terrain(st).ok().and_then(|s| block_at(s, at)) {
                        Some(b) if b.0 == e.placed => back.push((at, BlockId(e.original))),
                        Some(_) => {}
                        // 区块没载着：过一会儿再还原。
                        None => tracker.place(e.pos, e.original, e.placed, now, TEMP_BLOCK_TTL_MS),
                    }
                }
                if back.is_empty() {
                    return Ok(false);
                }
                st.land_bulk(&group(&back))
            })??;
        }
        temp.retain(|(_, t)| !t.is_empty());
        self.life.armor_ench.temp = temp;
        Ok(())
    }
}
