//! 前置关系图：找出永远解不开的任务。按依赖逐个解开，几千个任务也只走一遍。

use crate::Quest;
use std::collections::{BTreeMap, BTreeSet};

fn want(q: &Quest) -> usize {
    let all = q.requires.len();
    q.need.map_or(all, |n| (n as usize).min(all))
}

/// 要清掉前置才能让全书都解得开的任务；前置必须都指向书里有的任务。
pub(crate) fn stuck(quests: &BTreeMap<String, Quest>) -> Vec<String> {
    let mut after: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, q) in quests {
        for r in &q.requires {
            after.entry(r).or_default().push(id);
        }
    }
    let mut missing: BTreeMap<&str, usize> = quests
        .iter()
        .map(|(id, q)| (id.as_str(), want(q)))
        .collect();
    let mut ready: Vec<&str> = missing
        .iter()
        .filter(|(_, &n)| n == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut open: BTreeSet<&str> = ready.iter().copied().collect();
    let mut cut = Vec::new();
    // 环上找过的起点往后挪，避免每断一次都从头扫。
    let mut scan = quests.keys();
    let mut from: Option<&str> = None;
    loop {
        while let Some(done) = ready.pop() {
            for &next in after.get(done).into_iter().flatten() {
                let Some(n) = missing.get_mut(next) else {
                    continue;
                };
                *n = n.saturating_sub(1);
                if *n == 0 && open.insert(next) {
                    ready.push(next);
                }
            }
        }
        if open.len() == quests.len() {
            return cut;
        }
        while from.is_none_or(|id| open.contains(id)) {
            let Some(id) = scan.next() else { return cut };
            from = Some(id);
        }
        let Some(mut at) = from else { return cut };
        // 沿着没解开的前置往回走，第一个重复到的任务一定在环上。
        let mut walked = BTreeSet::new();
        while walked.insert(at) {
            let next = quests[at]
                .requires
                .iter()
                .find(|r| !open.contains(r.as_str()));
            let Some(next) = next else { break };
            at = next;
        }
        open.insert(at);
        ready.push(at);
        cut.push(at.to_owned());
    }
}
