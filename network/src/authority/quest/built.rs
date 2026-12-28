//! 整厂出货记 `plant:output/<厂名>`（件数）和 `plant:output/<厂名>/<货>`，多方块每次成形记 `structure:formed/<蓝图>`。
//! 归属与机器产出相同，按终端或控制器的位置认人。

use super::made::{owner_team, Spot};
use crate::authority::state::AuthorityState;
use mw_packs::quests::Event;
use mw_runtime::StateStore;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 记过成形的控制器存在这里，重启后不重复记。
const FORMED: &str = "quest_formed";

#[derive(Default)]
pub(super) struct Built {
    /// 记过、眼下还成形的（位置，蓝图）。
    formed: BTreeSet<(Spot, String)>,
    /// 各终端每种货上次读到的出厂件数。
    shipped: BTreeMap<(Spot, String), u64>,
}

impl Built {
    pub(super) fn load(&mut self, store: &mut dyn StateStore) -> anyhow::Result<()> {
        if let Some(bytes) = store.read_state(FORMED)? {
            self.formed = serde_json::from_slice(&bytes)?;
        }
        Ok(())
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> anyhow::Result<()> {
        if !self.formed.is_empty() {
            store.write_state(FORMED, &serde_json::to_vec(&self.formed)?)?;
        }
        Ok(())
    }
}

/// 任务书里有没有要靠这里上报的条件。
pub(super) fn watches(task: &str) -> bool {
    task.starts_with("signal plant:") || task.starts_with("signal structure:")
}

/// 读一遍当前维度的厂房和多方块。
pub(super) fn sample(st: &mut AuthorityState, dim: &str, now: u64) {
    let Some(factory) = st.factory.as_ref() else {
        return;
    };
    let (halls, structures) = (factory.plant_shipments(), factory.structure_tally());
    for (at, name, goods) in halls {
        let spot = (dim.to_owned(), [at.x, at.y, at.z]);
        st.story.quest.made.claim(&spot);
        let mut all = 0;
        for (key, total) in goods {
            let seen = &mut st.story.quest.made.built().shipped;
            let had = seen.insert((spot.clone(), key.clone()), total);
            // 读数从载入时的零起算；变小说明换了一座，只记底数。
            let new = total.saturating_sub(had.unwrap_or(0));
            if new > 0 {
                let n = u32::try_from(new).unwrap_or(u32::MAX);
                let key = key.strip_prefix("base:").unwrap_or(&key);
                let signal = format!("plant:output/{name}/{key}");
                record(st, &spot, at, &signal, n, now);
                all += new;
            }
        }
        if all > 0 {
            let n = u32::try_from(all).unwrap_or(u32::MAX);
            record(st, &spot, at, &format!("plant:output/{name}"), n, now);
        }
    }
    for (at, id) in structures {
        let spot = (dim.to_owned(), [at.x, at.y, at.z]);
        st.story.quest.made.claim(&spot);
        let Some(id) = id else {
            // 散了就忘掉：任务解锁前搭好的，拆一块装回去还能记上。
            st.story
                .quest
                .made
                .built()
                .formed
                .retain(|(s, _)| *s != spot);
            continue;
        };
        let name = id.strip_prefix("base:").unwrap_or(&id);
        let key = (spot.clone(), name.to_owned());
        if st.story.quest.made.built().formed.contains(&key) {
            continue;
        }
        let signal = format!("structure:formed/{name}");
        if record(st, &spot, at, &signal, 1, now) {
            st.story.quest.made.built().formed.insert(key);
        }
    }
}

/// 记给这个位置的队伍；认不出归属时返回 `false`。
fn record(
    st: &mut AuthorityState,
    spot: &Spot,
    at: BlockPos,
    signal: &str,
    n: u32,
    now: u64,
) -> bool {
    let Some(team) = owner_team(st, spot, at) else {
        return false;
    };
    let host = &mut st.story.quest;
    let event = Event::Signal(signal, n);
    host.ledger.team_mut(team).record(&host.book, event, now);
    true
}
