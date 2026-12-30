//! 露营小物右键交互：16 色坐垫坐下/起身，蛋糕 7 次右键进食与比较器 0–14 读数。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::hand_use::campfire::{block_at, terrain};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_diet::{DietDomain, Intent as DietIntent, Op as DietOp};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::camping::{
    cake_comparator_level, cake_next_block, cushion_seat_pos, is_cake, is_cushion,
};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 右键坐在坐垫上或吃一口蛋糕；不是这两类方块返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let Some(name) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .cloned()
    else {
        return Ok(None);
    };
    if is_cushion(&name) {
        return sit_on_cushion(st, views, player, pos);
    }
    if is_cake(&name) {
        return eat_cake(st, views, player, pos, &name);
    }
    Ok(None)
}

fn sit_on_cushion(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let seat = cushion_seat_pos(pos);
    let already = st.tools.campfires.seated.get(&player).copied() == Some(pos);
    if already {
        st.tools.campfires.seated.remove(&player);
        st.online.chat.tell(player, "已起身".into())?;
    } else {
        st.tools.campfires.seated.insert(player, pos);
        st.place_player(player, seat);
        st.online.chat.tell(player, "已坐下，移动即可起身".into())?;
    }
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let (revision, snap) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision,
        placements: snap.placements,
    })))
}

fn eat_cake(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    block_name: &str,
) -> Result<Option<Used>> {
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let creative = st.creative(player);
    let mut diet_stage = mw_mod_diet::DietStage::default();
    if !creative {
        let view = st.life.diets.view(player.0, false);
        if view
            .get(player.0)
            .is_some_and(mw_mod_diet::PlayerDiet::stuffed)
        {
            return Err(anyhow!("吃不下了"));
        }
        let intent = DietIntent {
            player: player.0,
            expect_rev: None,
            op: DietOp::Eat {
                food: ResKey::plain("cake".to_owned()),
            },
        };
        let checked = DietDomain::check(&view, &intent).map_err(|r| anyhow!("{r:?}"))?;
        DietDomain::apply(&view, &mut diet_stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    }
    let next_name = cake_next_block(block_name).context("cake state")?;
    let next_id = views.terrain.block_id(next_name).context("cake block")?;
    let mut stages = BaseStages::default();
    stages.terrain.set(pos, next_id);
    if !creative {
        let now_ms = st.world.now_ms();
        st.life.diets.commit(diet_stage, now_ms);
        st.life.diets.mark_ate(player.0, now_ms);
    }
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: ChunkPos::new(x, y, z),
    }))))
}

/// 读取 `pos` 处蛋糕的比较器读数（`0..=14`）；不是蛋糕也不是空气返回 `None`。
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::authority) fn read_cake_comparator(
    st: &AuthorityState,
    pos: [Coord; 3],
) -> Option<u8> {
    let snap = terrain(st).ok()?;
    let name = block_at(snap, pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .map_or("base:air", String::as_str);
    cake_comparator_level(name)
}

impl AuthorityState {
    /// 清理已离开坐垫或坐垫已被拆除的玩家坐姿记录。
    pub(in crate::authority) fn clear_stale_seats(&mut self) {
        if self.tools.campfires.seated.is_empty() {
            return;
        }
        let snap = terrain(self).ok();
        let stale: Vec<PlayerId> = self
            .tools
            .campfires
            .seated
            .iter()
            .filter(|(p, pos)| {
                let Some(feet) = self.player_feet(**p) else {
                    return true;
                };
                let seat = cushion_seat_pos(**pos);
                let dist2: f64 = (0..3).map(|i| (feet[i] - seat[i]).powi(2)).sum();
                let is_cush = snap
                    .and_then(|s| block_at(s, **pos))
                    .and_then(|b| self.catalog.block_names.get(b.0 as usize))
                    .is_some_and(|n| is_cushion(n));
                !is_cush || dist2 > 0.6 * 0.6
            })
            .map(|(p, _)| *p)
            .collect();
        for p in stale {
            self.tools.campfires.seated.remove(&p);
        }
    }
}
