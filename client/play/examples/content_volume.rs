//! 导出本局装配好的物品、来源、配方和工序，供 `tools/volume_stats.py` 统计体量。
//! cd client && cargo run --locked -p mw-play --features factory --example content_volume > /tmp/volume.tsv
//!
//! 每行以制表符分列：
//! - `item 键 名称 类别`
//! - `source 物品 方式 需要`
//! - `step 工位 投入 投入流体 产出 产出流体`
//!
//! 同一列里的多个键用逗号分开。
#[cfg(feature = "factory")]
fn main() {
    let (items, recipes) = mw_play::default_items().expect("物品与配方表应能装配");
    let book = mw_play::source_book(&items, &recipes);
    let stations = mw_play::station_book().expect("流体配方应能读取");
    for id in items.ids() {
        let def = items.get(id);
        println!("item\t{}\t{}\t{:?}", def.key, def.name, def.category);
        for s in book.of(&def.key) {
            println!("source\t{}\t{:?}\t{}", def.key, s.way, s.needs.join(","));
        }
    }
    for r in recipes.all() {
        let need: Vec<&str> = r
            .ingredients()
            .iter()
            .map(|s| items.get(s.item).key.as_str())
            .collect();
        let out = &items.get(r.output.item).key;
        println!("step\t{}\t{}\t\t{out}\t", r.station, need.join(","));
    }
    for f in stations.fluids() {
        println!(
            "step\t{}\t{}\t{}\t{}\t{}",
            stations.worker(f).unwrap_or(&f.station),
            keys(&f.items_in),
            keys(&f.fluids_in),
            keys(&f.items_out),
            keys(&f.fluids_out)
        );
    }
    for s in mw_factory_host::plant_steps() {
        let names = |list: &[(&str, u32)]| {
            let keys: Vec<&str> = list.iter().map(|&(k, _)| k).collect();
            keys.join(",")
        };
        println!(
            "step\t{}\t{}\t\t{}\t",
            s.block,
            names(s.inputs),
            names(s.outputs)
        );
    }
    let (parts, feeds, plasma) = mw_content::survival::PLASMA_STEP;
    println!(
        "step\t{}\t{}\t{}\t\t{}",
        parts[0],
        parts.join(","),
        feeds.join(","),
        plasma.join(",")
    );
}

#[cfg(feature = "factory")]
fn keys(list: &[(String, u32)]) -> String {
    let keys: Vec<&str> = list.iter().map(|(k, _)| k.as_str()).collect();
    keys.join(",")
}

#[cfg(not(feature = "factory"))]
fn main() {}
