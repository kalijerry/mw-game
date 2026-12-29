//! 丢出在实时服上的落地：核对用的掉落域视图，和把生成差量改写成掉落域的文本命令。
//!
//! 实时服的掉落域还没接物品表（`DropsModule` 不带 `ItemRegistry`），键式的生成差量提交不了，
//! 与 `death_scatter` 一样走掉落域现有的文本命令 `spawn`，物品用世界物品表（`items.names`）里的序号。
//! 所以世界没有显式物品表、或被丢的物品不在表里（带附加数据的也不行）时丢出被拒，物品留在身上，一件不丢。
//! 命令里的位置与速度取毫米，与重放时读到的字节一致。

use super::death_scatter::{table_index, DROP_CAP};
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_items::ItemRegistry;
use mw_mod_drops::{DropStack, DropsRead, DropsSnapshot, DropsStage, DROPS_ID};
use std::sync::Arc;

/// 生成核对用的掉落域视图：只回答域修订、剩余容量和堆叠上限。
pub(super) struct SpawnView {
    rev: u64,
    room: u32,
    reg: Arc<ItemRegistry>,
}

impl SpawnView {
    pub(super) fn new(st: &AuthorityState) -> Self {
        let piles = st
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(DROP_CAP, |(_, s)| s.drop_count);
        Self {
            rev: st.world.revision(DROPS_ID).unwrap_or(0),
            room: DROP_CAP.saturating_sub(piles) as u32,
            reg: st.players.reg.clone(),
        }
    }
}

impl DropsRead for SpawnView {
    fn get(&self, _id: u64) -> Option<DropStack> {
        None
    }

    fn near(&self, _pos: [f64; 3], _r: f32) -> Vec<DropStack> {
        Vec::new()
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    fn room(&self) -> u32 {
        self.room
    }

    fn max_stack(&self, item: &str) -> Option<u32> {
        self.reg.id(item).map(|id| self.reg.max_stack(id))
    }
}

/// 掉落差量对应的世界写入载荷。只有生成、没有取走的差量（丢出、挖掘掉落）改写成一条或多行
/// `spawn` / `spawn_in` 文本命令；其余差量（拾取）按原样编码。在附着空间里丢出的位置已经是空间内的，要带上 `(dim, space_id, frame)`；
/// 站在载具上挖地上的方块，掉落仍在外层。
pub(super) fn payload(
    st: &AuthorityState,
    player: mw_session::PlayerId,
    cmd: &super::AuthorityCommand,
    stage: &DropsStage,
) -> Result<Vec<u8>> {
    let is_throw = matches!(cmd, super::AuthorityCommand::Throw { .. });
    let aboard_loc = st
        .aboard(player)
        .filter(|_| is_throw)
        .map(|a| mw_mod_drops::DropLocation::in_space(st.route.cur_dim.as_str(), a.space));
    // 船舱内丢出时 `player_rel_vel` 与 `spawn.vel` 均在局部空间坐标下，直接叠加并保持 `spawn_in`；
    // 脱离舱外时再由 `drop_space_exit` 换算至外层系。
    let rel_vel = if is_throw {
        st.player_rel_vel(player)
            .map(|v| if v.is_finite() { v } else { 0.0 })
    } else {
        [0.0; 3]
    };
    payload_with_vel(st, aboard_loc.as_ref(), None, rel_vel, stage)
}

/// 同 [`payload`]，但可显式指定目标空间；给了 `at` 就全部落在那一点。
pub(super) fn payload_in(
    st: &AuthorityState,
    loc: Option<&mw_mod_drops::DropLocation>,
    at: Option<[f64; 3]>,
    stage: &DropsStage,
) -> Result<Vec<u8>> {
    payload_with_vel(st, loc, at, [0.0; 3], stage)
}

fn payload_with_vel(
    st: &AuthorityState,
    loc: Option<&mw_mod_drops::DropLocation>,
    at: Option<[f64; 3]>,
    vel_add: [f32; 3],
    stage: &DropsStage,
) -> Result<Vec<u8>> {
    use mw_runtime::action::Stage;
    let spawns = stage.spawns();
    if spawns.is_empty() {
        return Ok(Stage::encode(stage));
    }
    if stage.remaining().next().is_some() {
        bail!("unsupported drops stage");
    }
    let mut lines = Vec::with_capacity(spawns.len());
    for spawn in spawns {
        if spawn.scatter {
            bail!("unsupported drops stage");
        }
        let item = table_index(st, &spawn.key).ok_or_else(|| anyhow!("item not in world table"))?;
        let vel = [0, 1, 2].map(|i| {
            let sum = f64::from(spawn.vel[i]) + f64::from(vel_add[i]);
            if sum.is_finite() {
                sum
            } else {
                f64::from(spawn.vel[i])
            }
        });
        lines.push(spawn_line(
            st,
            loc,
            (at.unwrap_or(spawn.pos), vel),
            (item, spawn.count, spawn.delay_ms),
        ));
    }
    Ok(lines.join("\n").into_bytes())
}

/// 一条掉落生成命令。位置与速度按米给，命令里取毫米；`item` 是世界物品表里的序号。
pub(super) fn spawn_line(
    st: &AuthorityState,
    loc: Option<&mw_mod_drops::DropLocation>,
    (pos, vel): ([f64; 3], [f64; 3]),
    (item, count, delay_ms): (u32, u32, u32),
) -> String {
    let mm = |v: [f64; 3]| v.map(|c| (c * 1000.0).round() as i64);
    let ([x, y, z], [u, v, w]) = (mm(pos), mm(vel));
    let head = format!("{x} {y} {z} {u} {v} {w} {item} {count} {delay_ms}");
    let cur_dim = st.route.cur_dim.as_str();
    match loc {
        Some(l) => match l.space {
            Some(space) => format!("spawn_in {head} {} 1 {space} {}", l.dim, l.frame),
            None => format!("spawn_in {head} {} 0 {}", l.dim, l.frame),
        },
        None if cur_dim != mw_mod_drops::DEFAULT_DIM => {
            format!(
                "spawn_in {head} {cur_dim} 0 {}",
                mw_mod_drops::DEFAULT_FRAME
            )
        }
        None => format!("spawn {head}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{pack_wire, AuthorityCommand};
    use mw_mod_drops::{DropsDomain, Plan};
    use mw_runtime::action::{Domain, ResKey};
    use mw_runtime::{ModuleSet, PackPlan, WorldConfig};
    use mw_world::NameTable;
    use std::collections::BTreeMap;

    fn minimal_state() -> AuthorityState {
        let blocks = Arc::new(NameTable::from_names(Vec::new()));
        let items = Arc::new(NameTable::from_names(vec!["base:stone".into()]));
        let mut set = ModuleSet::new();
        let plan = PackPlan {
            ordered: Vec::new(),
        };
        pack_wire::add_drops(&mut set, Some(&plan), &blocks, None);
        let world = set
            .build(WorldConfig {
                tick_ms: 50,
                threads: 1,
                ..Default::default()
            })
            .unwrap();
        let pub_map = Arc::new(std::sync::RwLock::new(BTreeMap::new()));
        let mut st = AuthorityState::for_test(world, blocks, items, pub_map, BTreeMap::new());
        st.catalog.explicit_items = true;
        st
    }

    fn one_spawn_stage(st: &AuthorityState, vel: [f32; 3]) -> DropsStage {
        let mut s = DropsStage::default();
        let view = SpawnView::new(st);
        let plan = Plan::Spawn {
            pos: [2.5, 2.0, 2.5],
            vel,
            key: ResKey::plain("base:stone"),
            count: 1,
            delay_ms: 1600,
            scatter: false,
            piles: 1,
        };
        DropsDomain::apply(&view, &mut s, &plan).unwrap();
        s
    }

    #[test]
    fn payload_adds_player_rel_vel_only_for_throw() {
        let st = minimal_state();
        let player = mw_session::PlayerId(1);
        let stage = one_spawn_stage(&st, [0.0, 1.5, -5.0]);
        let throw_cmd = AuthorityCommand::Throw {
            from: 0,
            count: 1,
            aim: [0, 32768],
        };
        let break_cmd = AuthorityCommand::Break {
            pos: [2, 1, 2],
            face: 1,
            expect_chunk_rev: 0,
        };

        let out =
            String::from_utf8(payload_with_vel(&st, None, None, [2.0, 0.5, -1.0], &stage).unwrap())
                .unwrap();
        assert_eq!(out, "spawn 2500 2000 2500 2000 2000 -6000 0 1 1600");

        let deck = mw_mod_drops::DropLocation::in_space("base:overworld", 9);
        let aboard_out = String::from_utf8(
            payload_with_vel(&st, Some(&deck), None, [1.2, 0.0, 0.4], &stage).unwrap(),
        )
        .unwrap();
        assert_eq!(
            aboard_out,
            "spawn_in 2500 2000 2500 1200 1500 -4600 0 1 1600 base:overworld 1 9 space:9"
        );

        let throw_no_presence =
            String::from_utf8(payload(&st, player, &throw_cmd, &stage).unwrap()).unwrap();
        assert_eq!(
            throw_no_presence,
            "spawn 2500 2000 2500 0 1500 -5000 0 1 1600"
        );
        let break_no_presence =
            String::from_utf8(payload(&st, player, &break_cmd, &stage).unwrap()).unwrap();
        assert_eq!(
            break_no_presence,
            "spawn 2500 2000 2500 0 1500 -5000 0 1 1600"
        );
    }
}
