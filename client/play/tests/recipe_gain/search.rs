//! 找能凭空变多的做法组合。
//!
//! 问的是一个线性规划：有没有一组非负的开工次数，让每样有限的东西净变化都不为负、
//! 至少一样为正。凭空就能一直拿的东西（抽水、泵油、空分，以及只用它们做出来的）不设限。
//! 按强连通分量拆开求解：有增殖时，一定有某个分量自己就能增殖。

use super::flows::Flow;
use std::collections::{BTreeMap, BTreeSet};

/// 凭空可得的东西：不投料的做法出的，以及投料全在这里面的做法出的。
fn free_things(all: &[Flow]) -> BTreeSet<&str> {
    let mut free = BTreeSet::new();
    loop {
        let before = free.len();
        for f in all {
            if f.inputs.iter().all(|(k, _)| free.contains(k.as_str())) {
                free.extend(f.outputs.iter().map(|(k, _)| k.as_str()));
            }
        }
        if free.len() == before {
            return free;
        }
    }
}

/// 有限的东西按“投料→产物”连成图，分出强连通分量。
fn components<'a>(all: &'a [Flow], free: &BTreeSet<&str>) -> Vec<BTreeSet<&'a str>> {
    let mut next: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut back: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for f in all {
        for (a, _) in f.inputs.iter().filter(|(k, _)| !free.contains(k.as_str())) {
            for (b, _) in f.outputs.iter().filter(|(k, _)| !free.contains(k.as_str())) {
                next.entry(a).or_default().insert(b);
                back.entry(b).or_default().insert(a);
            }
        }
    }
    // 两遍深搜：先按完成先后排序，再在反向图上收分量。
    let mut order = Vec::new();
    let mut seen = BTreeSet::new();
    for &root in next.keys() {
        let mut stack = vec![(root, false)];
        while let Some((node, done)) = stack.pop() {
            if done {
                order.push(node);
            } else if seen.insert(node) {
                stack.push((node, true));
                stack.extend(next.get(node).into_iter().flatten().map(|&n| (n, false)));
            }
        }
    }
    let mut taken = BTreeSet::new();
    let mut found = Vec::new();
    for root in order.into_iter().rev() {
        let mut part = BTreeSet::new();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if taken.insert(node) {
                part.insert(node);
                stack.extend(back.get(node).into_iter().flatten().copied());
            }
        }
        if !part.is_empty() {
            found.push(part);
        }
    }
    found
}

/// 在一个分量里求解；有增殖就返回用到的做法下标。
fn solve(all: &[Flow], free: &BTreeSet<&str>, part: &BTreeSet<&str>) -> Option<Vec<usize>> {
    let limited = |k: &str| !free.contains(k);
    let usable: Vec<usize> = (0..all.len())
        .filter(|&i| {
            let f = &all[i];
            f.inputs
                .iter()
                .all(|(k, _)| !limited(k) || part.contains(k.as_str()))
                && f.outputs.iter().any(|(k, _)| part.contains(k.as_str()))
        })
        .collect();
    let row: BTreeMap<&str, usize> = part.iter().enumerate().map(|(r, &k)| (k, r)).collect();
    // 每样东西一行（用掉的不超过做出的），最后一行限住总开工数。
    let (m, n) = (row.len() + 1, usable.len());
    let width = n + m + 1;
    let mut t = vec![vec![0.0f64; width]; m];
    let mut gain = vec![0.0f64; width];
    for (c, &i) in usable.iter().enumerate() {
        for (k, v) in &all[i].inputs {
            if let Some(&r) = row.get(k.as_str()) {
                t[r][c] += f64::from(*v);
                gain[c] -= f64::from(*v);
            }
        }
        for (k, v) in &all[i].outputs {
            if let Some(&r) = row.get(k.as_str()) {
                t[r][c] -= f64::from(*v);
            }
            if limited(k) {
                gain[c] += f64::from(*v);
            }
        }
        // 按列缩放，流体的毫升数和物品件数差几个数量级。
        let scale = t.iter().fold(1.0f64, |s, line| s.max(line[c].abs()));
        t.iter_mut().for_each(|line| line[c] /= scale);
        gain[c] /= scale;
        t[m - 1][c] = 1.0;
    }
    for (r, line) in t.iter_mut().enumerate() {
        line[n + r] = 1.0;
    }
    t[m - 1][width - 1] = 1.0;
    let mut basis: Vec<usize> = (n..n + m).collect();
    // 单纯形。先挑涨得最快的列；久了还没动静就改按最小下标挑，免得打转。
    // 目标一离开零就说明能增殖。
    for turn in 0.. {
        let mut rising = (0..width - 1).filter(|&c| gain[c] > 1e-9);
        let enter = if turn < 4 * width {
            rising.max_by(|&a, &b| gain[a].total_cmp(&gain[b]))?
        } else {
            rising.next()?
        };
        let leave = (0..m).filter(|&r| t[r][enter] > 1e-9).min_by(|&a, &b| {
            let ratio = |r: usize| t[r][width - 1] / t[r][enter];
            ratio(a).total_cmp(&ratio(b)).then(basis[a].cmp(&basis[b]))
        })?;
        let pivot = t[leave][enter];
        t[leave].iter_mut().for_each(|v| *v /= pivot);
        // 表很稀，只动主元行里非零的那些列。
        let line: Vec<(usize, f64)> = (t[leave].iter().copied().enumerate())
            .filter(|&(_, v)| v != 0.0)
            .collect();
        let others = t.iter_mut().enumerate().filter(|(r, _)| *r != leave);
        for target in others.map(|(_, l)| l).chain([&mut gain]) {
            let k = target[enter];
            if k != 0.0 {
                line.iter().for_each(|&(c, p)| target[c] -= k * p);
            }
        }
        basis[leave] = enter;
        // 右端列在目标行里记的是负的收益。
        if gain[width - 1] < -1e-9 {
            let used = (0..m).filter(|&r| basis[r] < n && t[r][width - 1] > 1e-9);
            return Some(used.map(|r| usable[basis[r]]).collect());
        }
    }
    None
}

/// 全部增殖组合。一个分量报一个，修掉再跑看有没有下一个。
pub fn gaining_sets(all: &[Flow]) -> Vec<String> {
    let free = free_things(all);
    let mut found = Vec::new();
    for part in components(all, &free) {
        let Some(used) = solve(all, &free, &part) else {
            continue;
        };
        let steps = used.iter().map(|&i| {
            let f = &all[i];
            format!("  {} {:?} → {:?}", f.how, f.inputs, f.outputs)
        });
        found.push(steps.collect::<Vec<_>>().join("\n"));
    }
    found
}
