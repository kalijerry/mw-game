//! 自定义玩法包（[`mw_packs::server`]）的操作回调。
//!
//! 回调在默认规则核对通过之后、提交之前调用；掉落和提示先记下，操作成功才生效。

use super::super::act_terrain::LocalTerrain;
use super::super::command::{AuthorityCommand, CommandReceipt};
use super::super::death_scatter::{table_index, DROP_CAP};
use super::super::recovery::{Refusal, RefuseRule};
use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, ensure, Result};
use mw_actions::base::{run_base_dig, BaseStages, BaseViews};
use mw_actions::enchant::DigTuning;
use mw_actions::reach::{check_aim_within, terrain_sight, Sight};
use mw_actions::{Action, Outcome, Request};
use mw_coord::{coord, Coord};
use mw_items::ItemRegistry;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_packs::server::{Handled, PackWorld, ServerPacks};
use mw_runtime::action::ResKey;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, CHUNK_SIZE};

struct View<'a> {
    terrain: Option<&'a TerrainSnapshot>,
    names: &'a [String],
    items: &'a ItemRegistry,
    drops_enabled: bool,
    drops: Vec<(String, u32)>,
    said: Vec<String>,
}

fn name_at<'a>(
    terrain: Option<&TerrainSnapshot>,
    names: &'a [String],
    at: BlockPos,
) -> Option<&'a String> {
    let id = terrain?.chunks.get(&at.chunk())?.get(at.local());
    names.get(id.0 as usize)
}

impl PackWorld for View<'_> {
    fn block(&self, at: BlockPos) -> Option<String> {
        name_at(self.terrain, self.names, at).cloned()
    }

    fn drop_item(&mut self, key: &str, count: u32) -> Result<(), String> {
        if !self.drops_enabled {
            return Err("本服停用了掉落物".into());
        }
        if count == 0 || self.items.id(key).is_none() {
            return Err(format!("掉不出物品：{key} x{count}"));
        }
        self.drops.push((key.to_owned(), count));
        Ok(())
    }

    fn tell(&mut self, message: &str) {
        self.said.push(message.to_owned());
    }
}

/// 一次回调攒下的结果；只有答复 [`Handled::Consumed`] 时才生效。
pub(in crate::authority) struct Effects {
    handled: Handled,
    drops: Vec<(String, u32)>,
    said: Vec<String>,
}

impl Effects {
    /// 掉落域的文本命令，没有掉落时为 `None`。`others` 是同一操作里默认规则要生成的堆数。
    /// 放不下或物品表里没有时整次操作被拒。
    pub(in crate::authority) fn drop_lines(
        &self,
        st: &AuthorityState,
        cell: [Coord; 3],
        others: usize,
    ) -> Result<Option<Vec<u8>>> {
        if self.drops.is_empty() {
            return Ok(None);
        }
        let piles = st
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(DROP_CAP, |(_, s)| s.drop_count);
        let room = DROP_CAP.saturating_sub(piles).saturating_sub(others);
        let center = cell.map(|v| v as f64 + 0.5);
        let mut lines = Vec::new();
        for (key, count) in &self.drops {
            let item = table_index(st, &ResKey::plain(key.clone()));
            let item = item.ok_or_else(|| anyhow!("item not in world table: {key}"))?;
            let reg = &st.players.reg;
            let id = reg.id(key).ok_or_else(|| anyhow!("unknown item: {key}"))?;
            let max = reg.max_stack(id).max(1);
            let stacks = count.div_ceil(max) as usize;
            ensure!(stacks <= room.saturating_sub(lines.len()), "地面掉落已满");
            let mut left = *count;
            while left > 0 {
                let n = left.min(max);
                left -= n;
                let vel = [0.0, 2.0, 0.0];
                lines.push(super::super::exec_throw::spawn_line(
                    st,
                    None,
                    (center, vel),
                    (item, n, 400),
                ));
            }
        }
        Ok(Some(lines.join("\n").into_bytes()))
    }

    /// 操作成功后把提示发给玩家。
    pub(in crate::authority) fn say(self, st: &mut AuthorityState, player: PlayerId) -> Result<()> {
        for line in self.said {
            st.chat.tell(player, line)?;
        }
        Ok(())
    }
}

fn call(
    st: &mut AuthorityState,
    player: PlayerId,
    ask: impl FnOnce(&ServerPacks, &mut View<'_>) -> Result<Handled, String>,
) -> Result<Effects> {
    let mut view = View {
        terrain: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map(|(_, t)| t),
        names: &st.block_names,
        items: &st.players.reg,
        drops_enabled: st.drops_enabled,
        drops: Vec::new(),
        said: Vec::new(),
    };
    let answer = ask(&st.custom, &mut view);
    let (drops, said) = (view.drops, view.said);
    match answer {
        Ok(handled) => Ok(Effects {
            handled,
            drops,
            said,
        }),
        Err(why) => {
            eprintln!(
                "mw-network: server pack rejected player {}: {why}",
                player.0
            );
            st.chat.tell(player, why)?;
            bail!(Refusal::of(RefuseRule::Unknown));
        }
    }
}

/// 包接管的一次挖掘：要另外生成的掉落，和提交后要发的提示。
pub(in crate::authority) type Taken = (Option<Vec<u8>>, Effects);

/// 挖掘默认规则核对通过后问各包。有包接管时，`outcome` 换成按“不掉落”重算的结果。
pub(in crate::authority) fn on_break(
    st: &mut AuthorityState,
    (views, terrain): (&BaseViews<'_>, &LocalTerrain),
    req: &Request,
    tuning: Option<&DigTuning>,
    outcome: &mut Outcome<BaseStages>,
) -> Result<Option<Taken>> {
    let Action::Break { pos, .. } = req.action else {
        return Ok(None);
    };
    if st.custom.is_empty() {
        return Ok(None);
    }
    let [x, y, z] = mw_mod_terrain::home(terrain, pos);
    let at = BlockPos::new(x, y, z);
    let snapshot = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
    let block = name_at(snapshot.map(|(_, t)| t), &st.block_names, at).cloned();
    let Some(block) = block else { return Ok(None) };
    let player = PlayerId(req.player);
    let effects = call(st, player, |packs, view| {
        packs.break_block(view, player.0, at, &block)
    })?;
    if effects.handled == Handled::Ignored {
        return Ok(None);
    }
    let face = mw_actions::base::brk::BREAK_NO_DROP;
    let req = Request {
        action: Action::Break { pos, face },
        ..req.clone()
    };
    *outcome = run_base_dig(views, &req, tuning)
        .map_err(|r| Refusal::measured(r, views, player.0, Some(pos)))?;
    let others = outcome.stages.drops.spawns().len();
    Ok(Some((effects.drop_lines(st, pos, others)?, effects)))
}

/// 主手右键方块：核对触达和视线后问各包。返回回执表示包接管了这次操作。
pub(in crate::authority) fn on_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<Option<CommandReceipt>> {
    let AuthorityCommand::Use {
        pos,
        face,
        hand: 0,
        expect_chunk_rev,
        ..
    } = *cmd
    else {
        return Ok(None);
    };
    if st.custom.is_empty() {
        return Ok(None);
    }
    let player = who.0;
    // 目标核对不过的交给默认规则去拒，包看不到这次操作。
    let aimed = [pos];
    let boxes = terrain_sight(views.terrain, &aimed);
    let chunk = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let Some(eye) = views.eye(player.0) else {
        return Ok(None);
    };
    let reach = views.reach(player.0);
    let seen = check_aim_within(reach, eye, pos, Sight::Block, &boxes).is_ok();
    let fresh = expect_chunk_rev == 0 || views.terrain.chunk_rev(chunk) == Some(expect_chunk_rev);
    if !seen || !fresh || views.terrain.block(pos).is_none() {
        return Ok(None);
    }
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let effects = call(st, player, |packs, view| {
        packs.use_block(view, player.0, at, face)
    })?;
    if effects.handled == Handled::Ignored {
        return Ok(None);
    }
    let receipt = match effects.drop_lines(st, pos, 0)? {
        Some(extra) => super::super::exec_act_commit::commit_stages(
            st,
            who,
            cmd,
            (at.chunk(), BaseStages::default(), None),
            Some(extra),
        )?,
        None => CommandReceipt {
            chunk: at.chunk(),
            revision: st.world.revision(TERRAIN_ID).unwrap_or(0),
            placements: st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .map_or(0, |(_, t)| t.placements),
        },
    };
    effects.say(st, player)?;
    Ok(Some(receipt))
}
