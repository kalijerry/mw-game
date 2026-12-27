//! 跃迁门扇区件要的厂房成品，生存里沿整厂工序都做得出来。

use std::collections::BTreeSet;

use mw_content::survival::reachable;
use mw_items::{ItemStack, Kind, Recipe};

const GOODS: [&str; 14] = [
    "concrete",
    "plate_steel",
    "profile_aluminum",
    "substrate_glass",
    "copper_busbar",
    "battery_pack_t2",
    "solar_panel_t3",
    "plate_rubber",
    "ic_g4",
    "control_board_t5",
    "display_panel_fine",
    "server_node",
    "robot_builder",
    "rocket_carrier",
];

#[test]
fn warp_sector_factory_goods_are_producible() {
    let (items, mut recipes) = mw_content::endgame_items().unwrap();
    // `made` 记整厂工序出过的料；有的中间料只在厂里流转，物品表里没有。
    // 石灰石和铝土矿是世界里直接挖的。
    let mut made: BTreeSet<String> = ["limestone", "ore_bauxite"].map(String::from).into();
    let stations = mw_content::station_book().unwrap();
    loop {
        let have = reachable(&items, &recipes, |_| true).unwrap();
        let mut added = false;
        // 工位配方和厂房工序的产物一样登记：投料齐了就算做得出。
        fn owned(list: &[(&str, u32)]) -> Vec<(String, u32)> {
            list.iter().map(|&(k, n)| (k.to_owned(), n)).collect()
        }
        let steps = mw_factory_host::plant_steps().map(|s| (owned(s.inputs), owned(s.outputs)));
        let benches = stations.fluids().iter();
        let benches = benches.map(|f| (f.items_in.clone(), f.items_out.clone()));
        for (inputs, outputs) in steps.chain(benches) {
            let ready = |k: &str| have.contains(k) || made.contains(k);
            if !inputs.iter().all(|(k, _)| ready(k)) {
                continue;
            }
            for (out, count) in outputs {
                if !made.insert(out.clone()) {
                    continue;
                }
                added = true;
                let Some(id) = items.id(&out) else {
                    continue;
                };
                recipes
                    .add(Recipe {
                        id: format!("plant_{out}"),
                        station: "hand".to_owned(),
                        kind: Kind::Process {
                            inputs: Vec::new(),
                            time_ms: 1,
                            energy: 0,
                        },
                        output: ItemStack::new(id, count),
                    })
                    .unwrap();
            }
        }
        if !added {
            let lost: Vec<_> = GOODS
                .iter()
                .filter(|g| !have.contains(**g) && !made.contains(**g))
                .collect();
            let short: BTreeSet<_> = mw_factory_host::plant_steps()
                .flat_map(|s| s.inputs.iter().map(|i| i.0))
                .filter(|k| !have.contains(*k) && !made.contains(*k))
                .collect();
            assert!(
                lost.is_empty(),
                "厂房成品做不出来：{lost:?}；缺料 {short:?}"
            );
            return;
        }
    }
}
