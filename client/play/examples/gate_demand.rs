//! 导出带数量、工时和耗电的全部做法，供 `tools/gate_demand.py` 从跃迁门反推主线总量。
//! cd client && cargo run --locked -p mw-play --features factory --example gate_demand > /tmp/demand.tsv
//!
//! 每行以制表符分列，料单写成 `键*数量`、逗号分隔；物品按件，流体按毫升，时间按毫秒：
//! - `item 键 名称`
//! - `raw 键`：挖世界地形方块直接掉落
//! - `source 键 方式 需要的键`
//! - `recipe 工位 产物 件数 工时 整批能量 投料`
//! - `fluid 工位 投料 投入流体 产出 产出流体 工时 整批能量`
//! - `plant 设备 厂房终端 投料 投入流体 产出 产出流体 工时 每秒耗电`
//! - `hall 厂房终端 图纸 图纸上的方块`

#[cfg(feature = "factory")]
mod export {
    use mw_items::Kind;
    use mw_world::{BlockId, BlockRegistry, Registry};

    fn list<K: AsRef<str>>(goods: &[(K, u32)]) -> String {
        let cells: Vec<String> = goods
            .iter()
            .map(|(k, n)| format!("{}*{n}", k.as_ref()))
            .collect();
        cells.join(",")
    }

    pub fn run() {
        let (items, recipes) = mw_play::default_items().expect("物品与配方表应能装配");
        let book = mw_play::source_book(&items, &recipes);
        for id in items.ids() {
            let def = items.get(id);
            println!("item\t{}\t{}", def.key, def.name);
            for s in book.of(&def.key) {
                println!("source\t{}\t{:?}\t{}", def.key, s.way, s.needs.join(","));
            }
        }
        let mut blocks = Registry::new();
        mw_worldgen::Palette::register(&mut blocks).expect("地形方块应能登记");
        for block in (0..blocks.len()).filter_map(|i| blocks.def(BlockId(i as _))) {
            if let Some(key) = mw_sandbox::mapping::drop_for_block(&items, &block.name) {
                println!("raw\t{key}");
            }
        }
        for r in recipes.all() {
            let (ms, energy) = match &r.kind {
                Kind::Process {
                    time_ms, energy, ..
                } => (*time_ms, *energy),
                _ => (0, 0),
            };
            let inputs: Vec<(&str, u32)> = r
                .ingredients()
                .iter()
                .map(|s| (items.get(s.item).key.as_str(), u32::from(s.count)))
                .collect();
            println!(
                "recipe\t{}\t{}\t{}\t{ms}\t{energy}\t{}",
                r.station,
                items.get(r.output.item).key,
                r.output.count,
                list(&inputs)
            );
        }
        let stations = mw_play::station_book().expect("流体配方应能读取");
        for f in stations.fluids() {
            println!(
                "fluid\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                stations.worker(f).unwrap_or(&f.station),
                list(&f.items_in),
                list(&f.fluids_in),
                list(&f.items_out),
                list(&f.fluids_out),
                f.time_ms,
                f.energy
            );
        }
        for print in mw_factory_host::HALL_PRINTS {
            let mut blocks = std::collections::BTreeMap::<&str, u32>::new();
            for name in print.layout().into_values() {
                *blocks
                    .entry(name.split(':').next().unwrap_or(name))
                    .or_default() += 1;
            }
            let blocks: Vec<(&str, u32)> = blocks.into_iter().collect();
            println!(
                "hall\t{}\t{}\t{}",
                print.terminal_block,
                print.id,
                list(&blocks)
            );
        }
        for s in mw_factory_host::all_work() {
            println!(
                "plant\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                s.block,
                s.terminal,
                list(&s.inputs),
                list(&s.fluids_in),
                list(&s.outputs),
                list(&s.fluids_out),
                s.ms,
                s.power
            );
        }
    }
}

fn main() {
    #[cfg(feature = "factory")]
    export::run();
}
