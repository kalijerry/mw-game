//! “机器产出”条件：定时读自家机器做完的批次，记成 `made:<物品>` 和 `made_fluid:<流体>` 计数，
//! 并按每样用料另记一份 `made:<物品>/<用料>`，任务可以只认某一种做法。
//! 整厂出货与多方块成形同一套归属，见 `built`。
//!
//! 机器记在最后放置或操作它的玩家名下，跟着那个人的队伍走；没记到人时看所在地块的队伍，
//! 再不然全服只有一队在线就记给它。只读工厂，不改结算。

use super::{built, team_key, TEAM_BIT};
use crate::authority::command::AuthorityCommand;
use crate::authority::state::AuthorityState;
use mw_factory_host::MachineOutput;
use mw_packs::quests::{Book, Event};
use mw_runtime::StateStore;
use mw_session::PlayerId;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 存机器归属的域名。
const OWNERS: &str = "quest_owners";
const EVERY_MS: u64 = 1000;
/// 每个维度每次最多读这么多台，超出的下一次接着读。
const PER_STEP: usize = 512;
/// 放置和操作过、还没认出是不是机器的坐标上限。
const TOUCHED: usize = 4096;

/// 一批的产出（计数名、件数或毫升）和用料。
struct Batch {
    outputs: Vec<(String, u32)>,
    used: Vec<String>,
}

fn bare(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

fn batch(machine: &MachineOutput) -> Batch {
    let items = machine.items.iter().map(|(k, n)| ("made", k, n));
    let fluids = machine.fluids.iter().map(|(k, n)| ("made_fluid", k, n));
    Batch {
        outputs: items
            .chain(fluids)
            .map(|(kind, key, n)| (format!("{kind}:{}", bare(key)), *n))
            .collect(),
        used: machine.used.iter().map(|k| bare(k).to_owned()).collect(),
    }
}

/// 这几批要记的计数。
fn signals(batch: &Batch, batches: u64) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for (name, n) in &batch.outputs {
        let total = batches.saturating_mul(u64::from(*n));
        let total = total.min(u64::from(u32::MAX)) as u32;
        out.push((name.clone(), total));
        out.extend(batch.used.iter().map(|u| (format!("{name}/{u}"), total)));
    }
    out
}

/// 维度键名加方块坐标。
pub(super) type Spot = (String, [mw_coord::Coord; 3]);

#[derive(Default)]
pub(in crate::authority) struct Made {
    /// 书里有产出条件时才读机器。
    wanted: bool,
    owners: BTreeMap<Spot, u64>,
    touched: BTreeMap<Spot, u64>,
    /// 各机器上次读到的完工批次数，和那时正在做的批次。
    seen: BTreeMap<Spot, (u64, Option<Batch>)>,
    /// 各维度下次读的时钟和接着读的位置。
    turns: BTreeMap<String, (u64, Option<BlockPos>)>,
    built: built::Built,
}

impl Made {
    pub(super) fn watch(&mut self, book: &Book) {
        self.wanted = (book.to_layer().quests.iter())
            .flat_map(|q| &q.tasks)
            .map(|t| t.key())
            .any(|k| k.starts_with("signal made") || built::watches(&k));
    }

    pub(super) fn load(&mut self, store: &mut dyn StateStore) -> anyhow::Result<()> {
        if let Some(bytes) = store.read_state(OWNERS)? {
            let list: Vec<(Spot, u64)> = serde_json::from_slice(&bytes)?;
            self.owners = list.into_iter().collect();
        }
        self.built.load(store)
    }

    /// 这个位置刚被人放过或操作过：归属记给那个人。
    pub(super) fn claim(&mut self, spot: &Spot) {
        if let Some(player) = self.touched.remove(spot) {
            self.owners.insert(spot.clone(), player);
        }
    }

    pub(super) fn built(&mut self) -> &mut built::Built {
        &mut self.built
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> anyhow::Result<()> {
        if !self.owners.is_empty() {
            let list: Vec<(&Spot, &u64)> = self.owners.iter().collect();
            store.write_state(OWNERS, &serde_json::to_vec(&list)?)?;
        }
        self.built.save(store)
    }
}

/// 玩家放了方块或操作了工厂方块。
pub(in crate::authority) fn touched(
    st: &mut AuthorityState,
    player: PlayerId,
    cmd: &AuthorityCommand,
) {
    let pos = match cmd {
        AuthorityCommand::PlaceBlock { pos, .. } | AuthorityCommand::Factory { pos, .. } => *pos,
        _ => return,
    };
    let dim = st.route.cur_dim.as_str().to_owned();
    let made = &mut st.story.quest.made;
    if made.touched.len() >= TOUCHED {
        made.touched.clear();
    }
    made.touched.insert((dim, pos), player.0);
}

/// 工厂推进之后调用，当前维度。
pub(in crate::authority) fn sample(st: &mut AuthorityState) {
    if !st.story.quest.made.wanted || st.online.active_players.is_empty() {
        return;
    }
    let dim = st.route.cur_dim.as_str().to_owned();
    let now = st.story.quest.clock();
    let (next, after) = (st.story.quest.made.turns.get(&dim).copied()).unwrap_or_default();
    if now < next {
        return;
    }
    built::sample(st, &dim, now);
    let Some(factory) = st.factory.as_ref() else {
        return;
    };
    let read = factory.machine_outputs(after, PER_STEP);
    let cursor = (read.len() == PER_STEP).then(|| read[PER_STEP - 1].pos);
    st.story
        .quest
        .made
        .turns
        .insert(dim.clone(), (now + EVERY_MS, cursor));
    for machine in read {
        let spot = (dim.clone(), [machine.pos.x, machine.pos.y, machine.pos.z]);
        st.story.quest.made.claim(&spot);
        let made = &mut st.story.quest.made;
        // 第一次见到或换了一台机器时只记底数。
        let now_doing = batch(&machine);
        let kept = machine.running.then(|| batch(&machine));
        let had = made.seen.insert(spot.clone(), (machine.done, kept));
        let Some((had, was_doing)) = had else {
            continue;
        };
        let Some(batches) = machine.done.checked_sub(had).filter(|&n| n > 0) else {
            continue;
        };
        // 上次读时在做的那批才是刚做完的；那时空着就按现在的。
        let counts = signals(was_doing.as_ref().unwrap_or(&now_doing), batches);
        if let Some(team) = owner_team(st, &spot, machine.pos) {
            let host = &mut st.story.quest;
            for (signal, n) in &counts {
                let event = Event::Signal(signal, *n);
                host.ledger.team_mut(team).record(&host.book, event, now);
            }
        }
    }
}

/// 这个位置的产出记给谁；认不出归属时为空。
pub(super) fn owner_team(st: &mut AuthorityState, spot: &Spot, pos: BlockPos) -> Option<u64> {
    if let Some(&player) = st.story.quest.made.owners.get(spot) {
        return Some(team_key(st, PlayerId(player)));
    }
    if let Some(team) = st.packs.claims.as_ref().and_then(|c| c.owner_at(pos)) {
        return Some(TEAM_BIT | team);
    }
    let online: Vec<PlayerId> = st.online.active_players.keys().copied().collect();
    let all: BTreeSet<u64> = online.into_iter().map(|p| team_key(st, p)).collect();
    all.first().copied().filter(|_| all.len() == 1)
}
