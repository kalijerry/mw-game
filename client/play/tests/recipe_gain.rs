//! 只投一样料的做法首尾相接后不能越做越多：压板、切齿轮的增产不能靠拆解端刷回原料。
//!
//! 两个版本分别查。合成格与机器配方、流体配方、整厂工序都算进图里；
//! 流体投料不计量（水、溶剂这类几乎白给），带两样以上物品料的做法不成边。
#![cfg(feature = "factory")]

use mw_packs::Edition;
use std::collections::{BTreeMap, BTreeSet};

/// 本来就该越做越多的环（取料、培养），按环上任一物品豁免，逐条写明原因。
const EXEMPT: &[(&str, &str)] = &[("culture_sample", "菌种靠营养液培养，本来就是增殖")];

#[derive(Clone)]
struct Edge {
    from: String,
    to: String,
    ratio: f64,
    how: String,
}

fn edge(all: &mut Vec<Edge>, how: &str, inputs: &[(String, u32)], outputs: &[(String, u32)]) {
    let kinds: BTreeSet<&str> = inputs.iter().map(|(k, _)| k.as_str()).collect();
    let [from] = kinds.iter().copied().collect::<Vec<_>>()[..] else {
        return;
    };
    let need: u32 = inputs.iter().map(|&(_, n)| n).sum();
    for (to, n) in outputs.iter().filter(|(_, n)| *n > 0) {
        all.push(Edge {
            from: from.to_owned(),
            to: to.clone(),
            ratio: f64::from(*n) / f64::from(need),
            how: how.to_owned(),
        });
    }
}

/// 物品配方只有一个产出，第二产出在机器装配时并进去，这里照样并。
fn byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    use mw_content::shard_items::*;
    [
        ore_byproducts(),
        ore_grade_byproducts(),
        ore_route_byproducts(),
        recycle_byproducts(exists),
        mix_byproducts(exists),
        comb_byproducts(exists),
        farm_byproducts(exists),
        textile_byproducts(exists),
        era_byproducts(exists),
        electric_byproducts(exists),
        sample_byproducts(exists),
    ]
    .concat()
}

/// 同一次出的碎粉还能合回主产出时，算进主产出的件数里，免得分开看两条边各自都不超。
fn fold(
    out: &mut [(String, u32)],
    recipes: &mw_items::RecipeRegistry,
    key: &impl Fn(mw_items::ItemId) -> String,
) {
    let Some((main, rest)) = out.split_first_mut() else {
        return;
    };
    let mut quarters = 0.0;
    for (side, n) in rest.iter() {
        for r in recipes
            .all()
            .iter()
            .filter(|r| key(r.output.item) == main.0)
        {
            let [only] = &r.ingredients()[..] else {
                continue;
            };
            if key(only.item) == *side {
                quarters += f64::from(*n * r.output.count) / f64::from(only.count);
                break;
            }
        }
    }
    // 件数放大四倍保留零头，调用方按比例用。
    main.1 = main.1 * 4 + (quarters * 4.0).round() as u32;
    for side in rest {
        side.1 *= 4;
    }
}

fn edges(edition: Edition) -> Vec<Edge> {
    let (items, recipes) = mw_play::edition_items(edition).unwrap();
    let key = |id| items.get(id).key.clone();
    let mut all = Vec::new();
    let extra = byproducts(&|k| items.id(k).is_some());
    for r in recipes.all() {
        let inputs: Vec<_> = (r.ingredients().iter())
            .map(|s| (key(s.item), s.count))
            .collect();
        let mut out = vec![(key(r.output.item), r.output.count)];
        out.extend(
            (extra.iter())
                .filter(|(id, ..)| id == &r.id)
                .map(|(_, k, n)| (k.clone(), *n)),
        );
        fold(&mut out, &recipes, &key);
        let inputs: Vec<_> = inputs.into_iter().map(|(k, n)| (k, n * 4)).collect();
        edge(&mut all, &r.station, &inputs, &out);
    }
    for f in mw_play::station_book().unwrap().fluids() {
        edge(&mut all, &f.station, &f.items_in, &f.items_out);
    }
    let own = |list: &[(&str, u32)]| {
        list.iter()
            .map(|&(k, n)| (k.to_owned(), n))
            .collect::<Vec<_>>()
    };
    for s in mw_factory_host::plant_steps() {
        edge(&mut all, s.block, &own(s.inputs), &own(s.outputs));
    }
    all
}

/// 找一个倍率大于一的环（按边的下标）。对数取负后跑松弛，还能松就说明有环。
fn gaining_cycle(all: &[Edge]) -> Option<Vec<usize>> {
    let mut best: BTreeMap<&str, f64> = BTreeMap::new();
    let mut via: BTreeMap<&str, usize> = BTreeMap::new();
    let nodes: BTreeSet<&str> = all.iter().flat_map(|e| [&*e.from, &*e.to]).collect();
    for _ in 0..nodes.len() {
        let mut moved = None;
        for (i, e) in all.iter().enumerate() {
            let gain = best.get(&*e.from).copied().unwrap_or(0.0) + e.ratio.ln();
            if gain > best.get(&*e.to).copied().unwrap_or(0.0) + 1e-9 {
                best.insert(&e.to, gain);
                via.insert(&e.to, i);
                moved = Some(&*e.to);
            }
        }
        let mut node = moved?;
        // 前驱链一旦成环就是增殖环，不用等满轮数。
        let mut seen = BTreeSet::new();
        while let Some(&i) = via.get(node) {
            if !seen.insert(node) {
                let start = node;
                let mut cycle = Vec::new();
                loop {
                    let i = via[node];
                    cycle.push(i);
                    node = &all[i].from;
                    if node == start {
                        cycle.reverse();
                        return Some(cycle);
                    }
                }
            }
            node = &all[i].from;
        }
    }
    None
}

/// 全部增殖环：每找到一个就记下并拆掉环里倍率最高的那条边，直到没有。
fn gaining_cycles(mut all: Vec<Edge>) -> Vec<String> {
    let mut found = Vec::new();
    while let Some(cycle) = gaining_cycle(&all) {
        let total: f64 = cycle.iter().map(|&i| all[i].ratio).product();
        let path: Vec<String> = (cycle.iter())
            .map(|&i| {
                format!(
                    "{} -[{} x{}]-> {}",
                    all[i].from, all[i].how, all[i].ratio, all[i].to
                )
            })
            .collect();
        let exempt = cycle
            .iter()
            .any(|&i| EXEMPT.iter().any(|(k, _)| *k == all[i].from));
        if !exempt {
            found.push(format!("{total:.3}：{}", path.join("；")));
        }
        let top = *cycle
            .iter()
            .max_by(|&&a, &&b| all[a].ratio.total_cmp(&all[b].ratio))
            .unwrap();
        all.remove(top);
    }
    found
}

#[test]
fn no_single_input_loop_gains() {
    let mut bad = Vec::new();
    for edition in Edition::ALL {
        let found = gaining_cycles(edges(edition));
        bad.extend(found.into_iter().map(|c| format!("{} {c}", edition.id())));
    }
    assert!(
        bad.is_empty(),
        "绕一圈会变多（{} 条）：\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_search_reports_a_loop_that_gains() {
    let mut all = Vec::new();
    let one = |k: &str, n| vec![(k.to_owned(), n)];
    edge(&mut all, "mill", &one("ingot", 4), &one("plate", 5));
    edge(&mut all, "crush", &one("plate", 1), &one("dust", 1));
    edge(&mut all, "smelt", &one("dust", 1), &one("ingot", 1));
    let found = gaining_cycles(all);
    assert_eq!(found.len(), 1);
    assert!(found[0].starts_with("1.250"), "{}", found[0]);
}
