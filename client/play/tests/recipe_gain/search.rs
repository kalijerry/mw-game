//! 找能凭空变多的做法组合。
//!
//! 问的是一个线性规划：有没有一组非负的开工次数，让每样有限的东西净变化都不为负、
//! 至少一样为正。凭空就能一直拿的东西（抽水、泵油、空分，以及只用它们做出来的）不设限。
//! 按强连通分量拆开求解：有增殖时，一定有某个分量自己就能增殖。

use super::flows::Flow;
use std::collections::{BTreeMap, BTreeSet};

/// 反复使用的载体（按键名前缀）：从取之不尽的料里提东西，用完洗干净接着用。
/// 提出来的算开采；载体自己仍是有限的，多出一个照样报。
const CARRIERS: &[&str] = &["li_sorbent"];

/// 凭空可得的东西：不投料的做法出的，以及投料全在这里面的做法出的。
/// 载体进几个出几个时只是过一下手，不算投料。
fn free_things(all: &[Flow]) -> BTreeSet<&str> {
    let carrier = |k: &str| CARRIERS.iter().any(|c| k.starts_with(c));
    let held = |list: &[(String, u32)]| -> u32 {
        let carried = list.iter().filter(|(k, _)| carrier(k));
        carried.map(|(_, n)| n).sum()
    };
    let mut free = BTreeSet::new();
    loop {
        let before = free.len();
        for f in all {
            let kept = held(&f.inputs) == held(&f.outputs);
            let fed = |k: &str| free.contains(k) || (kept && carrier(k));
            if f.inputs.iter().all(|(k, _)| fed(k)) {
                let made = f.outputs.iter().map(|(k, _)| k.as_str());
                free.extend(made.filter(|k| !carrier(k)));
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
///
/// 单纯形：每样东西一行（用掉的不超过做出的），右端都是零，所以要找的就是一条
/// 收益为正、哪一行都拦不住的射线。右端改记一列各不相同的小数来挑出基行（字典序法），
/// 免得在原地打转。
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
    let (m, n) = (row.len(), usable.len());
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
    }
    for (r, line) in t.iter_mut().enumerate() {
        line[n + r] = 1.0;
        line[width - 1] = 1.0 + (r * 7919 % m) as f64 / m as f64;
    }
    let mut basis: Vec<usize> = (n..n + m).collect();
    loop {
        let rising = (0..width - 1).filter(|&c| gain[c] > 1e-9);
        let enter = rising.max_by(|&a, &b| gain[a].total_cmp(&gain[b]))?;
        let ratio = |r: usize| t[r][width - 1] / t[r][enter];
        let leave = (0..m)
            .filter(|&r| t[r][enter] > 1e-9)
            .min_by(|&a, &b| ratio(a).total_cmp(&ratio(b)));
        let Some(leave) = leave else {
            // 这一列想开多少开多少，跟着它涨的做法合起来就是增殖组合。
            let along = (0..m).filter(|&r| basis[r] < n && t[r][enter] < -1e-9);
            let mut used: Vec<usize> = along.map(|r| usable[basis[r]]).collect();
            used.extend(usable.get(enter));
            return Some(used);
        };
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
    }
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
