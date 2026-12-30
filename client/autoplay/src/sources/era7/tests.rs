//! `era7` 来源表补充的单元测试。

use super::*;
use crate::know::Book;

fn make_items(keys: &[&str]) -> ItemRegistry {
    let rows: Vec<String> = keys
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","name":"{k}","category":"material","max_stack":64}}"#))
        .collect();
    let json = format!(r#"{{"items":[{}]}}"#, rows.join(","));
    ItemRegistry::from_json(&json).expect("valid test items json")
}

#[test]
fn registers_far_tungsten_only_when_voyage_console_and_ore_exist() {
    let full = make_items(&[VOYAGE_CONSOLE, FAR_ORE_TUNGSTEN]);
    let mut ways = BTreeMap::new();
    era7_ways(&full, &mut ways);
    assert_eq!(ways[FAR_ORE_TUNGSTEN].len(), 1);
    assert_eq!(
        ways[FAR_ORE_TUNGSTEN][0].how,
        How::Machine(VOYAGE_CONSOLE.into(), "voyage:far:ore_tungsten".into())
    );

    let missing_console = make_items(&[FAR_ORE_TUNGSTEN]);
    let mut empty = BTreeMap::new();
    era7_ways(&missing_console, &mut empty);
    assert!(empty.is_empty());
}

#[test]
fn chip_g2_plant_chain_prices_finite_and_beats_unobtainable_scrap_recipe() {
    let mut keys = vec![
        "boule_silicon",
        "mask_blank",
        "copper_plate",
        "wire",
        "sand",
        "dimm_line",
        "server_reject",
        "ic_g2",
    ];
    for step in CHIP_G2_STEPS {
        keys.push(step.station);
        keys.push(step.out);
    }
    keys.sort_unstable();
    keys.dedup();
    let items = make_items(&keys);

    let mut book = Book::empty();
    for raw in [
        "boule_silicon",
        "mask_blank",
        "copper_plate",
        "wire",
        "sand",
        "distilled_water",
        "oxygen",
        "hydrogen",
        "molten_tin",
        "naphtha",
        "dimm_line",
        "wafer_saw_t5",
        "wafer_cleaner_t5",
        "wafer_implanter_t5",
        "film_coater_t5",
        "mask_writer_t5",
        "wafer_stepper_t5",
        "layer_etcher_t5",
        "wafer_etcher_t5",
        "frame_stamper_t5",
        "die_bonder_t5",
        "wire_bonder_t5",
        "mold_press_t5",
        "trim_tester_t5",
    ] {
        book.add(raw, Way::bare(How::Grid(format!("raw_{raw}")), 1, 1.0));
    }
    // 报废拆解配方：输入 server_reject 无来源。
    book.add(
        "ic_g2",
        Way {
            how: How::Machine("dimm_line".into(), "fluid:dimm_line:ic_g2".into()),
            inputs: vec![("server_reject".into(), 1)],
            out: 4,
            secs: 16.0,
        },
    );
    book.price(&items);
    assert!(book.cost("ic_g2").is_infinite());

    let mut extra = BTreeMap::new();
    era7_ways(&items, &mut extra);
    for (item, list) in extra {
        for way in list {
            book.add(&item, way);
        }
    }
    book.price(&items);
    assert!(book.cost("ic_g2").is_finite());
    let best = book
        .ways("ic_g2")
        .iter()
        .min_by(|a, b| {
            book.way_cost(&items, a)
                .total_cmp(&book.way_cost(&items, b))
        })
        .expect("ic_g2 has a way");
    assert_eq!(
        best.how,
        How::Machine("trim_tester_t5".into(), "plant:pack:trim_tester_t5".into())
    );
}
