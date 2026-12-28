//! 连锁挖掘（[`mw_actions::chain`]）在服务端的一层：按权威地形和编辑权选格，提交后结算饱食与历练。

use crate::authority::exec_act_commit::chunk_of_cell;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_actions::chain::{chains, select};
use mw_actions::enchant::DigTuning;
use mw_coord::Coord;
use mw_mod_player::Mode;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos};

/// 一次连锁的候选格，和结算时要用的方块信息。
pub(super) struct Picked {
    pub(super) cells: Vec<[Coord; 3]>,
    name: String,
    hardness_ms: u32,
}

/// 与点中格同一种、发令人改得动的相连格子。连锁没开、方块不能连或吃不饱时为空。
pub(super) fn pick(
    st: &AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    origin: [Coord; 3],
) -> Option<Picked> {
    let core = st.players.core(player)?;
    let items = st.players.registry();
    let held = core.active().held().map(|h| items.get(h.item).key.as_str());
    let rules = st.server.srv_world.chain.holding(held);
    let creative = core.mode == Mode::Creative;
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let at = |c: [Coord; 3]| -> Option<BlockId> {
        let cell = BlockPos::new(c[0], c[1], c[2]);
        Some(terrain.chunks.get(&cell.chunk())?.get(cell.local()))
    };
    let kind = at(origin)?;
    let name = st.catalog.block_names.get(kind.0 as usize)?;
    if !chains(name) {
        return None;
    }
    let fed = match st.life.diets.get(player.0) {
        Some(diet) if !creative => {
            rules.fed_cells(diet.bar(), diet.saturation(), diet.exhaustion())
        }
        _ => usize::MAX,
    };
    let cells = select(origin, rules.extra_limit().min(fed), |c| {
        at(c) == Some(kind)
            && st.grants.can_edit(ticket, chunk_of_cell(c)).is_some()
            && st.claims_allow_edit(player, c)
    });
    Some(Picked {
        cells,
        name: name.clone(),
        hardness_ms: st
            .catalog
            .block_table
            .spec(kind)
            .map_or(0, |s| s.hardness_ms),
    })
}

/// 提交成功之后：每个带出的格子多耗饱食，天然矿石照样给历练。
pub(super) fn settle(
    st: &mut AuthorityState,
    player: PlayerId,
    picked: &Picked,
    done: &[mw_actions::chain::Extended],
) {
    if st.creative(player) || done.is_empty() {
        return;
    }
    let per = st.server.srv_world.chain.hunger_micro;
    st.life.diets.record_activity(
        player.0,
        mw_mod_diet::Activity {
            extra_micro: per.saturating_mul(u32::try_from(done.len()).unwrap_or(u32::MAX)),
            ..Default::default()
        },
    );
    let mut xp = 0u64;
    for cell in done {
        let base = st
            .life
            .xp
            .settle_break(cell.pos, picked.hardness_ms, &picked.name);
        xp = xp.saturating_add(
            cell.tuning
                .as_ref()
                .map_or(base, |t: &DigTuning| t.xp(base)),
        );
    }
    crate::authority::exec_xp::award_xp(st, player, xp);
}
