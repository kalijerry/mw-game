//! 把一个版本里的合成格与机器配方、流体配方、整厂工序摊成同一种“投什么、出什么”。
//! 流体键名前面加 `~`，和物品分开。

use mw_packs::Edition;

pub struct Flow {
    pub how: String,
    pub inputs: Vec<(String, u32)>,
    pub outputs: Vec<(String, u32)>,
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

fn fluids(list: &[(String, u32)]) -> impl Iterator<Item = (String, u32)> + '_ {
    list.iter().map(|(k, n)| (format!("~{k}"), *n))
}

fn own<'a>(list: &'a [(&str, u32)], prefix: &'a str) -> impl Iterator<Item = (String, u32)> + 'a {
    list.iter().map(move |&(k, n)| (format!("{prefix}{k}"), n))
}

pub fn flows(edition: Edition) -> Vec<Flow> {
    let (items, recipes) = mw_play::edition_items(edition).unwrap();
    let key = |id| items.get(id).key.clone();
    let extra = byproducts(&|k| items.id(k).is_some());
    let mut all = Vec::new();
    for r in recipes.all() {
        let inputs = r
            .ingredients()
            .into_iter()
            .map(|s| (key(s.item), s.count))
            .collect();
        let mut outputs = vec![(key(r.output.item), r.output.count)];
        outputs.extend(recipes.extras(&r.id).iter().map(|s| (key(s.item), s.count)));
        let side = extra.iter().filter(|(id, ..)| id == &r.id);
        outputs.extend(side.map(|(_, k, n)| (k.clone(), *n)));
        all.push(Flow {
            how: format!("{}@{}", r.id, r.station),
            inputs,
            outputs,
        });
    }
    for f in mw_play::station_book().unwrap().fluids() {
        let mut inputs = f.items_in.clone();
        inputs.extend(fluids(&f.fluids_in));
        let mut outputs = f.items_out.clone();
        outputs.extend(fluids(&f.fluids_out));
        let how = format!("流体配方@{}", f.station);
        all.push(Flow {
            how,
            inputs,
            outputs,
        });
    }
    for s in mw_factory_host::plant_flows() {
        all.push(Flow {
            how: format!("整厂工序@{}", s.block),
            inputs: own(s.inputs, "").chain(own(s.fluids_in, "~")).collect(),
            outputs: own(s.outputs, "").chain(own(s.fluids_out, "~")).collect(),
        });
    }
    all
}
