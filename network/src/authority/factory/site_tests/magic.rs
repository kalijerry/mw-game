//! 蒸馏器与谐质网络设备的站点页：交料、按按钮、取成品，页面种类和状态行。

use super::{host_with_block, FactoryHost, TERMINAL};
use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
use mw_world::BlockPos;
use std::collections::BTreeMap;

fn page(host: &FactoryHost) -> mw_packs::SitePage {
    let data = host.window_data([TERMINAL.x, TERMINAL.y, TERMINAL.z]);
    mw_packs::SitePage::decode(&data.expect("站点页")).expect("可解码")
}

fn run(host: &mut FactoryHost, kind: Kind, item: &str, n: u32) {
    let intent = Intent {
        expect_rev: None,
        op: FactoryOp {
            kind,
            pos: [TERMINAL.x, TERMINAL.y, TERMINAL.z],
            item: item.into(),
            n,
        },
    };
    let checked = check_in(&host.view(), &intent).unwrap();
    let mut stage = FactoryStage::default();
    apply_in(&host.view(), &mut stage, &checked.plan).unwrap();
    host.commit(&stage).unwrap();
}

#[test]
fn herbs_go_into_the_distillery_and_extract_comes_back() {
    let (mut host, snap) = host_with_block("base:herb_distillery");
    run(&mut host, Kind::Insert, "herb_bundle", 2);
    run(&mut host, Kind::Insert, "bucket_water", 1);
    assert!(page(&host).actions.iter().any(|a| a.key == "start"));
    run(&mut host, Kind::Configure, "site:start", 1);
    // 没接线缆：一直没电，不出货。
    let tick = BTreeMap::from([([0, 0, 0], 1)]);
    host.step(&snap, &tick, 30_000).unwrap();
    let stalled = page(&host)
        .rows
        .iter()
        .any(|(k, v)| k == "still" && *v == mw_packs::SiteValue::Key("no_power".into()));
    assert!(stalled);
    // 电网供上电（宿主喂的就是这条命令）后蒸完这一批。
    let at = BlockPos::new(TERMINAL.x, TERMINAL.y, TERMINAL.z);
    let sites = host.state_mut().sites.as_mut().expect("站点已装配");
    sites
        .command(mw_packs::DISTILL_ID, "power", at, "1")
        .unwrap();
    sites.advance(30_000).unwrap();
    host.step(&snap, &tick, 1).unwrap();
    let (item, n) = page(&host)
        .actions
        .iter()
        .filter_map(|a| mw_packs::parse_take(&a.key))
        .find(|(i, _)| *i == "herb_extract")
        .map(|(i, n)| (i.to_owned(), n))
        .expect("药草精应在出货盘");
    assert_eq!(item, "herb_extract");
    run(&mut host, Kind::Take, &item, n);
    // 倒完水的空桶也能拿回来。
    run(&mut host, Kind::Take, "bucket", 1);
    let left = page(&host).actions;
    assert!(!left.iter().any(|a| mw_packs::parse_take(&a.key).is_some()));
}

#[test]
fn essence_network_devices_show_their_state() {
    for (block, kind) in [
        ("base:essence_terminal", "essence_terminal"),
        ("base:essence_tank", "essence_tank"),
        ("base:essence_converter", "essence_port"),
        ("base:essence_auto_workbench", "essence_bench"),
    ] {
        let (host, _) = host_with_block(block);
        let page = page(&host);
        assert_eq!(page.kind, kind);
        assert!(!page.rows.is_empty(), "{block}");
    }
}

/// 给祭台看的假世界：半径 3 的一圈是法阵标记，别处是成熟麦子（给祭台供谐能）。
struct Circle;

impl mw_factory_host::WorldAccess for Circle {
    fn block_name(&self, pos: BlockPos) -> Option<String> {
        let (x, z) = (pos.x - TERMINAL.x, pos.z - TERMINAL.z);
        let ring = pos.y == TERMINAL.y && (25..49).contains(&(4 * (x * x + z * z)));
        let name = match ring {
            true => "base:ritual_circle_mark",
            false => "base:crop_wheat_s4",
        };
        Some(name.into())
    }
    fn set_block(&mut self, _: BlockPos, _: &str) -> bool {
        false
    }
}

#[test]
fn only_a_rite_that_goes_through_raises_the_quest_tally() {
    let (mut host, _) = host_with_block("base:ritual_altar");
    let at = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let tally = |host: &FactoryHost| host.quest_tally(at, Ok("rite_calm")).expect("祭台有次数");
    assert_eq!(tally(&host), ("magic:rite_calm".to_owned(), 0));
    // 没有法阵也没有供奉物：按钮按得下去，仪式不成。
    run(&mut host, Kind::Configure, "site:rite_calm", 1);
    assert_eq!(tally(&host).1, 0);
    run(&mut host, Kind::Insert, "herb_bundle", 16);
    let sites = host.state_mut().sites.as_mut().expect("站点已装配");
    for _ in 0..600 {
        sites.advance(1_000).unwrap();
        sites.pump_world::<mw_packs::AltarView>(mw_packs::ALTAR_ID, &mut Circle);
    }
    run(&mut host, Kind::Configure, "site:rite_calm", 1);
    assert_eq!(tally(&host).1, 1);
    let wet = host.quest_tally(at, Ok("rite_irrigate")).map(|t| t.0);
    assert_eq!(wet.as_deref(), Some("magic:rite_wet"));
    assert_eq!(host.quest_tally(at, Ok("power_on")), None);
}

#[test]
fn greenhouse_work_raises_the_quest_tally_only_when_it_happens() {
    let (mut host, _) = host_with_block("base:greenhouse_t3");
    let at = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let stored = |host: &FactoryHost| host.quest_tally(at, Err("seed_wheat")).expect("种子库");
    let pressed = |host: &FactoryHost, key: &str| host.quest_tally(at, Ok(key)).expect("温室");
    assert_eq!(stored(&host), ("farm:seed_bank".to_owned(), 0));
    run(&mut host, Kind::Insert, "seed_wheat", 1);
    assert_eq!(stored(&host).1, 1);
    assert_eq!(pressed(&host, "breed"), ("farm:breed".to_owned(), 1));
    assert_eq!(pressed(&host, "synth").0, "farm:synth");
    let module = "greenhouse_module_growth_t3";
    let put = |host: &FactoryHost| host.quest_tally(at, Err(module)).expect("模块");
    assert_eq!(put(&host), ("farm:gh_module".to_owned(), 0));
    run(&mut host, Kind::Insert, module, 1);
    assert_eq!(put(&host).1, 1);
    assert_eq!(host.quest_tally(at, Ok("unbank")), None);
    assert_eq!(pressed(&host, "warmer").0, "farm:shift_temp");
    let warm = pressed(&host, "warmer").1;
    run(&mut host, Kind::Configure, "site:warmer", 1);
    assert_eq!(pressed(&host, "warmer").1, warm + 1);
    assert_eq!(pressed(&host, "fertilize").0, "farm:fertilize");
    assert_eq!(pressed(&host, "irrigate").0, "farm:water");
}
