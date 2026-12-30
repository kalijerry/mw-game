//! 连锁挖掘（[`mw_actions::chain`]）在服务端的一层：按权威地形和编辑权选格，提交后结算饱食与历练。

use crate::authority::exec_act_commit::chunk_of_cell;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_actions::chain::{chains, is_log, is_ore, select, select_vein};
use mw_actions::enchant::DigTuning;
use mw_actions::reach::{block_reach, check_reach};
use mw_coord::Coord;
use mw_mod_containers::ContainersRead;
use mw_mod_player::{Mode, PlayerRead};
use mw_player::{PlayerConfig, Posture};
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
    snap: &dyn PlayerRead,
    origin: [Coord; 3],
) -> Option<Picked> {
    let core = snap.core(player.0)?;
    let items = snap.registry();
    let held = core.active().held();
    let held_key = held.map(|h| items.get(h.item).key.as_str());
    let rules = st.server.srv_world.chain.holding(held_key);
    let creative = core.mode == Mode::Creative;
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let at = |c: [Coord; 3]| -> Option<BlockId> {
        let cell = BlockPos::new(c[0], c[1], c[2]);
        Some(terrain.chunks.get(&cell.chunk())?.get(cell.local()))
    };
    let block = at(origin)?;
    let table = &st.catalog.block_table;
    let spec = table.spec(block)?;
    if !chains(&spec.name)
        || !spec.breakable()
        || spec.container.is_some()
        || table.body(block).is_some()
        || mw_mod_containers::lock_slots(&spec.name).is_some()
    {
        return None;
    }

    let diet = st.life.diets.get(player.0);
    let limit = rules.extra_limit();
    let zone = mw_worldgen::realm::zone(origin);
    let can_mine = |c: [Coord; 3]| {
        // 点中的格子已经过试炼检查。不能从外面连入另一座矿厅。
        let in_other_hall = st.route.cur_dim.as_str() == "base:overworld"
            && mw_worldgen::realm::zone(c).is_some_and(|n| Some(n) != zone);
        let [x, y, z] = c;
        let machine = st
            .factory
            .as_ref()
            .is_some_and(|host| host.is_machine(BlockPos::new(x, y, z)));
        let boxes = &st.chests.containers;
        !in_other_hall
            && !machine
            && boxes.chest(c).is_none()
            && boxes.disposal(c).is_none()
            && boxes.access(c).is_none()
            && st.grants.can_edit(ticket, chunk_of_cell(c)).is_some()
            && st.claims_allow_edit(player, c)
    };
    let cells = if is_ore(&spec.name) || is_log(&spec.name) {
        if creative || limit == 0 || spec.name.ends_with(mw_sandbox::deposit::PLACED_SUFFIX) {
            return None;
        }
        let diet = diet?;
        let fed = if st.omni_carried(player) {
            usize::MAX
        } else {
            let spent = diet
                .exhaustion()
                .saturating_add(st.life.diets.pending_exhaustion(player.0))
                .saturating_add(mw_mod_diet::ExhaustionRates::default().block_break);
            rules.fed_cells(diet.bar(), diet.saturation(), spent)
        };
        if fed == 0 {
            return None;
        }
        let held = held?;
        let tool = items.tool_spec(held)?;
        let durability = items.tool_durability(held)?.0;
        let posture = Posture::of(snap.crouching(player.0), snap.prone(player.0));
        let mut eye = core.pose.pos;
        eye[1] += f64::from(PlayerConfig::default().eye_of(posture));
        let reach = block_reach() + core.active().loadout(items).reach_bonus() as f32;
        select_vein(
            origin,
            (limit, fed),
            (tool.tier, durability),
            |c| (at(c) == Some(block)).then_some((spec.name.as_str(), spec.min_tier)),
            |c| {
                can_mine(c)
                    && !st.life.xp.is_placed_ore(c)
                    && check_reach(eye, c, reach).is_ok()
            },
        )
    } else {
        // 天然石土沿用原来的连锁规则与范围。
        if !can_mine(origin) {
            return None;
        }
        let fed = match diet {
            Some(diet) if !creative => {
                rules.fed_cells(diet.bar(), diet.saturation(), diet.exhaustion())
            }
            _ => usize::MAX,
        };
        select(origin, limit.min(fed), |c| at(c) == Some(block) && can_mine(c))
    };
    Some(Picked {
        cells,
        name: spec.name,
        hardness_ms: spec.hardness_ms,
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
