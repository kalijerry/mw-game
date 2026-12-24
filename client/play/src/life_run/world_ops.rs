//! 要读写世界的生命类操作：开门、睡觉、死亡遗物、进食。

use super::Rig;
use crate::actions::{
    close_players, open_players, Aim, SpecTable, TerrainSnap, WorldWriter, ACTIONS_ID, LOCAL_PLAYER,
};
use crate::doors::DoorIds;
use crate::game::VoxelGame;
use crate::survival::Survival;
use glam::DVec3;
use mw_actions::life::LifeAction;
use mw_items::ItemStack;
use mw_mod_containers::Containers;
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_mod_vitals::Op as VitalsOp;
use mw_player::PlayerConfig;
use mw_runtime::action::Reject;
use mw_world::{take_pos, BlockAccess, BlockPos, Coord};
use std::sync::Arc;
mod life_die;

fn cell(v: DVec3) -> [Coord; 3] {
    [
        v.x.floor() as Coord,
        v.y.floor() as Coord,
        v.z.floor() as Coord,
    ]
}

/// 只有位姿的本机玩家，开门与睡觉不需要背包。
fn bare_player(items: &Arc<mw_items::ItemRegistry>, feet: DVec3) -> PlayersState {
    let pose = Pose {
        pos: feet.to_array(),
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut players = PlayersState::new(items.clone());
    players.insert(LOCAL_PLAYER, PlayerCore::new(pose), 0);
    players
}

impl VoxelGame {
    /// 玩家点了 `at` 处的木门：上下两半在一次请求里一起切换。区块没加载、够不着或不是门时返回假。
    pub(crate) fn life_toggle_door(&mut self, at: BlockPos) -> bool {
        let reg = self.registry.clone();
        let Some(ids) = DoorIds::lookup(&*reg) else {
            return false;
        };
        let Some(id) = self.dim.streamer.world().block(at) else {
            return false;
        };
        let Some((lower, ..)) = ids.pair(at, id) else {
            return false;
        };
        let lower = [lower.x, lower.y, lower.z];
        let feet = self.player.body.pos;
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        let Some(p) = self.dim.simulation.edit(ACTIONS_ID) else {
            return false;
        };
        let specs = p
            .actions
            .specs
            .get_or_insert_with(|| Arc::new(SpecTable::build(&reg, &p.base.items, &self.bindings)))
            .clone();
        let world = self.dim.streamer.world_mut();
        let snap = TerrainSnap::capture(
            world,
            &reg,
            specs,
            &p.actions.terrain,
            cell(feet),
            Aim::Block(lower),
        );
        let mut players = bare_player(&items, feet);
        let mut boxes = Containers::new(items);
        let mut store = WorldWriter {
            world,
            reg: &reg,
            refused: 0,
        };
        let rig = Rig {
            players: &mut players,
            terrain: &snap,
            store: &mut store,
            tstate: &mut p.actions.terrain,
            boxes: &mut boxes,
            env: None,
        };
        let done = self
            .life
            .dom
            .execute(rig, LifeAction::Door { lower }, now)
            .is_ok();
        let _ = p.actions.terrain.take_changes();
        if done {
            self.mark_door_cells(at);
        }
        done
    }

    fn mark_door_cells(&mut self, at: BlockPos) {
        for d in [[0, 0, 0], [0, 1, 0], [0, -1, 0]] {
            self.dim.streamer.mark_interactive(at.offset(d));
        }
    }

    /// 睡在 `bed`：绑定个人重生点；单人即“全员入睡”，夜晚或天气允许时跳到下一次日出。
    /// 返回要给玩家看的提示，没睡成也已绑定重生点（只是不能跳夜）。够不着床时没有提示。
    pub(crate) fn life_sleep(&mut self, bed: BlockPos) -> Option<String> {
        let target = [bed.x, bed.y, bed.z];
        let all = LifeAction::Sleep {
            bed: target,
            all_asleep: true,
        };
        match self.sleep_run(bed, all) {
            Ok(_) => Some(crate::i18n::tr("play.bed.slept")),
            Err(Reject::Invalid(msg)) => {
                let bind = LifeAction::Sleep {
                    bed: target,
                    all_asleep: false,
                };
                self.sleep_run(bed, bind).ok()?;
                Some(crate::i18n::tr_args("play.bed.bound", &[("msg", msg)]))
            }
            Err(_) => None,
        }
    }

    /// 靠着篝火 `fire` 过夜：睡到天亮，不绑定重生点。不是夜里、够不着都返回 `None`。
    pub(crate) fn rest_by_fire(&mut self, fire: BlockPos) -> Option<String> {
        let rest = LifeAction::Sleep {
            bed: [fire.x, fire.y, fire.z],
            all_asleep: true,
        };
        self.sleep_run(fire, rest).ok()?;
        Some(crate::i18n::tr("play.campfire.rested"))
    }

    fn sleep_run(&mut self, bed: BlockPos, action: LifeAction) -> Result<(), Reject> {
        let reg = self.registry.clone();
        let feet = self.player.body.pos;
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        let p = self
            .dim
            .simulation
            .edit(ACTIONS_ID)
            .ok_or(Reject::Missing)?;
        let specs = p
            .actions
            .specs
            .get_or_insert_with(|| Arc::new(SpecTable::build(&reg, &p.base.items, &self.bindings)))
            .clone();
        let world = self.dim.streamer.world_mut();
        let target = [bed.x, bed.y, bed.z];
        let snap = TerrainSnap::capture(
            world,
            &reg,
            specs,
            &p.actions.terrain,
            cell(feet),
            Aim::Block(target),
        );
        let mut players = bare_player(&items, feet);
        let mut boxes = Containers::new(items);
        let mut store = WorldWriter {
            world,
            reg: &reg,
            refused: 0,
        };
        let rig = Rig {
            players: &mut players,
            terrain: &snap,
            store: &mut store,
            tstate: &mut p.actions.terrain,
            boxes: &mut boxes,
            env: Some(self.env.domain_mut()),
        };
        let ran = self.life.dom.execute(rig, action, now);
        self.env.refresh();
        ran?;
        if let Some(rp) = players.core(LOCAL_PLAYER).and_then(|c| c.respawn) {
            self.life.respawn = Some(DVec3::from(rp.pos.map(f64::from)));
            self.life.respawn_bed = rp.bed.map(|b| BlockPos::new(b[0], b[1], b[2]));
            self.life.respawn_dim = self.dims.active().clone();
        }
        Ok(())
    }
}
