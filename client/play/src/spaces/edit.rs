//! 在附着空间里挖和放。大环上还认箱子、熔炉、工作台和能离开地面运转的机器。

use super::SpaceHost;
use crate::game::VoxelGame;
use crate::survival::{Hand, Survival};
use mw_player::{FrameOutput, MiningEvent, UseAction};
use mw_space_store::SpaceKey;
use mw_world::body::home_of;
use mw_world::{can_stand, BlockId, BlockPos, BlockRegistry, AIR};

impl SpaceHost {
    /// 能不能把这种方块放在 `key` 上。
    pub(super) fn accepts(
        &self,
        registry: &dyn BlockRegistry,
        key: SpaceKey,
        block: BlockId,
    ) -> bool {
        let yard = self.yard.as_ref();
        if self.rings.contains_key(&key) {
            mw_forge_ring::takes(registry, block) || yard.is_some_and(|y| y.carries(block))
        } else {
            yard.is_some_and(|y| y.takes(registry, block))
        }
    }
}

impl VoxelGame {
    pub(super) fn edit_space(
        &mut self,
        key: SpaceKey,
        out: &FrameOutput,
        held: (Option<BlockId>, Hand),
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        if matches!(out.mining, MiningEvent::Break(_)) || out.action.is_some() {
            self.dim.spaces.orphans.touched(key);
        }
        if let MiningEvent::Break(c) = out.mining {
            self.dig_space(key, BlockPos::new(c.x, c.y, c.z), survival, notices);
        } else if let (Some(UseAction::Place(c)), Some(hit), (Some(block), hand)) =
            (out.action, out.target, held)
        {
            let turn = self.placement_ctx(hit, &out.camera);
            let block = self.registry.placement(block, &turn);
            let at = BlockPos::new(c.x, c.y, c.z);
            self.fill_space(key, at, (block, hand), survival, notices);
        }
    }

    /// 改过一格后告诉工厂；载具还要重算重量，挖断的部分分出去。改不了时把那一格换回 `old`，返回假。
    pub(super) fn reweigh(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        old: BlockId,
        survival: Option<&mut Survival<'_>>,
    ) -> bool {
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut().filter(|y| y.fleet.pose(key).is_some()) else {
            host.note_cell(key, at);
            return true;
        };
        host.works.touch(key);
        match yard.fleet.edited(&mut host.spaces, &yard.catalog, key, at) {
            Some(out) => {
                self.settle_outcome(out, survival);
                true
            }
            None => {
                if let Some(space) = host.spaces.get_mut(key) {
                    space.set(at, old);
                }
                false
            }
        }
    }
}

impl VoxelGame {
    fn dig_space(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        let Some(space) = self.dim.spaces.spaces.get_mut(key) else {
            return;
        };
        if space.get(at) == AIR {
            return;
        }
        let home = home_of(&*space, &*self.registry, at).map_or(at, |(home, _)| home);
        if !self.can_unpack(key, home, survival.as_deref()) {
            notices.push(crate::i18n::tr("play.vehicle.bag_full"));
            return;
        }
        let at = self.strip_body(key, at);
        let world_at = self.dim.spaces.world_center(key, at);
        let Some(old) = self
            .dim
            .spaces
            .spaces
            .get_mut(key)
            .and_then(|s| s.set(at, AIR))
        else {
            return;
        };
        if !self.reweigh(key, at, old, survival.as_deref_mut()) {
            return;
        }
        if let Some(world_at) = world_at {
            self.dim.spaces.note_break(old, world_at);
        }
        let inside = self.unpack(key, at);
        self.hand_out(inside, true, survival.as_deref_mut());
        let Some(space) = self.dim.spaces.spaces.get_mut(key) else {
            return;
        };
        // 没了支撑的花草跟着消失。
        let above = at.offset([0, 1, 0]);
        let top = space.get(above);
        let broke_top = top != AIR && !can_stand(&*space, &*self.registry, above, top);
        if broke_top {
            space.set(above, AIR);
        }
        self.dim.spaces.notify_fall_cell(key, at);
        if broke_top {
            self.dim.spaces.notify_fall_cell(key, above);
        }
        let tool = survival.as_ref().and_then(|s| s.inv.held());
        self.direct_finish(tool, survival, notices);
    }
}

impl VoxelGame {
    fn fill_space(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        (block, hand): (BlockId, Hand),
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        let ring = self.dim.spaces.rings.contains_key(&key);
        let fits = self.dim.spaces.accepts(&*self.registry, key, block);
        if !(fits || ring && self.works_on_ring(block)) {
            notices.push(crate::i18n::tr(match ring {
                true => "play.space.not_yet",
                false => "play.vehicle.no_fit",
            }));
            return;
        }
        let Some(space) = self.dim.spaces.spaces.get_mut(key) else {
            return;
        };
        if ring {
            if let Err(msg) = super::ring::check_ring_place(space, at) {
                notices.extend(msg);
                return;
            }
        }
        let old = space.get(at);
        if old == block || !can_stand(&*space, &*self.registry, at, block) {
            return;
        }
        let Some(fills) = self.body_room(key, at, block) else {
            notices.push(crate::i18n::tr("play.space.no_room"));
            return;
        };
        for (cell, fill) in fills {
            self.dim.spaces.put_cell(key, cell, fill);
        }
        let space = self.dim.spaces.spaces.get_mut(key);
        if space.and_then(|s| s.set(at, block)).is_none() {
            return;
        }
        if !self.reweigh(key, at, old, survival.as_deref_mut()) {
            return;
        }
        self.dim.spaces.note_place(key, at, block);
        self.dim.spaces.notify_fall_cell(key, at);
        if let Some(s) = survival {
            s.consume_from(hand);
        }
    }
}
