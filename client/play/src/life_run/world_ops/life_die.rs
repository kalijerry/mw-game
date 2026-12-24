//! 从 `world_ops` 拆出：`life_die`、`life_eat`、`life_eat_slot` 等。

use super::*;

/// 遗物箱域状态里的内容写回单机箱子。域里的箱子格数与方块一致，不足时补空格。
pub(in super::super) fn sync_relic(
    boxes: &Containers,
    shared: &crate::chests::SharedChest,
    pos: BlockPos,
) {
    let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
    let Some(domain) = boxes.get([pos.x, pos.y, pos.z]) else {
        return;
    };
    let mut after: Vec<Option<ItemStack>> = domain.slots().to_vec();
    after.resize(chest.slots().len().max(after.len()), None);
    chest.slots = after;
}

impl VoxelGame {
    /// 处理本机玩家的当前一次死亡：生存模式在死亡处放遗物箱并搬走背包，创造模式只标记。
    /// 每个死亡序号只办一次，已办过或没有背包可搬时返回 `None`。返回遗物箱所在格。
    pub(crate) fn life_die(&mut self, s: &mut Survival<'_>, at: DVec3) -> Option<BlockPos> {
        let seq = self.life.dom.rec().death_seq;
        let reg = self.registry.clone();
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        // 掉出世界的死亡（低于 y=1）改在世界出生点放箱。
        let base = if at.y < 1.0 { self.admin.spawn } else { at };
        let eye = base + DVec3::Y * f64::from(PlayerConfig::default().eye_height);
        let mut players = open_players(s, &items, eye)?;
        let p = self.dim.simulation.edit(ACTIONS_ID)?;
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
            cell(base),
            Aim::Free,
        );
        let mut boxes = Containers::new(items.clone());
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
        let done = match self.life.dom.execute(rig, LifeAction::Die { seq }, now) {
            Ok(done) => done,
            Err(Reject::Missing) => return None,
            Err(_) => {
                // 核对不过（比如脚下没有可放箱的空格）：身上的东西原样留着，记为已办。
                let _ = self.life.dom.vitals_op(VitalsOp::MarkRelic { seq }, now);
                return None;
            }
        };
        let _ = p.actions.terrain.take_changes();
        close_players(&players, &items, s);
        // 回执：13、状态、箱位置（同 `put_pos`）、移入总件数。状态 2 才放了箱。
        if done.output.get(1) != Some(&2) {
            return None;
        }
        let pos = take_pos(&mut done.output.get(2..)?).ok()?;
        let (boxes_ref, world) = (&boxes, self.dim.streamer.world());
        let shared = p.base.chests.chest_at(world, pos)?;
        sync_relic(boxes_ref, &shared, pos);
        Some(pos)
    }

    /// 吃掉当前手持格的一件食物：饮食域核对能吃，玩家域扣一件，同一次提交。
    pub(crate) fn life_eat(&mut self, s: &mut Survival<'_>) -> bool {
        let slot = s.inv.selected;
        self.life_eat_slot(s, slot)
    }

    /// 吃背包第 `slot` 格的东西；吃不了返回 `false`，状态不变。
    pub(crate) fn life_eat_slot(&mut self, s: &mut Survival<'_>, slot: usize) -> bool {
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        let eye = self.player.body.pos + DVec3::Y * f64::from(PlayerConfig::default().eye_height);
        let Some(mut players) = open_players(s, &items, eye) else {
            return false;
        };
        let slot = u16::try_from(slot).unwrap_or(u16::MAX);
        let ok = self
            .life
            .dom
            .light_with(&mut players, &items, LifeAction::Eat { slot }, now)
            .is_ok();
        if ok {
            close_players(&players, &items, s);
        }
        ok
    }
}
