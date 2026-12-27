//! 黄磷电炉的尾气回用：接了煤气锅炉的摆法能一直出料，不接气罐满了就停。

mod cover_common;

use cover_common::Site;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_factory::{cover_item, CoverWant};
use mw_power::SourceKind;
use mw_world::{BlockPos, BlockRegistry};

const FURNACE: BlockPos = BlockPos::new(6, 4, 6);
const BOILER: BlockPos = BlockPos::new(7, 4, 6);
const OUTPUT: u64 = 270;

fn place(s: &mut Site, pos: BlockPos, block: &str) {
    let id = s.reg.lookup(&format!("base:{block}")).unwrap();
    s.world.set_block(pos, id);
}

/// 黄磷由燃烧塔抽走，锅炉的汽也有去处；锅炉的水一直够。
fn tend(s: &mut Site, with_boiler: bool) {
    let water = mw_content::chem_fluid_id("water").unwrap();
    s.state.industry.with_machine(FURNACE, |m| {
        let mut tank = m.tanks_out[0].write().unwrap();
        let all = tank.amount();
        tank.drain(all);
    });
    if with_boiler {
        s.state.industry.with_machine(BOILER, |m| {
            let mut steam = m.tanks_out[0].write().unwrap();
            let all = steam.amount();
            steam.drain(all);
            let mut feed = m.tanks_in[1].write().unwrap();
            let room = 4000 - feed.amount();
            let _ = feed.fill(water, room);
        });
    }
}

/// 电缆另一头登记一个三档免费电源。
fn power(s: &mut Site, at: BlockPos) {
    let spec = SiteSpec {
        tier: 3,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: OUTPUT,
        },
    };
    let factory = &mut s.state.industry.shop.factory;
    factory.set_site_terminals_for("test", &[(at, spec)]);
    s.state.advance(1_000).unwrap();
    let factory = &mut s.state.industry.shop.factory;
    let i = factory.power.site_source(at).unwrap();
    factory.plant.grid_mut().set_free_output(i, OUTPUT);
}

/// 跑五分钟，返回炼掉的干磷精矿。
fn smelted(with_boiler: bool) -> u32 {
    let mut s = Site::open();
    place(&mut s, FURNACE, "phosphorus_furnace");
    let source = BlockPos::new(4, 4, 6);
    place(&mut s, BlockPos::new(5, 4, 6), "cable_t3");
    if with_boiler {
        place(&mut s, BOILER, "gas_boiler");
    }
    s.feed();
    power(&mut s, source);
    let loads = [("dry_apatite", 64), ("coke", 32), ("powder_quartz", 32)];
    for (key, n) in loads {
        let item = s.id(key);
        let put = s
            .state
            .industry
            .with_machine(FURNACE, |m| m.input.insert(item, n));
        assert_eq!(put, Some(n), "{key}");
    }
    if with_boiler {
        // 电炉朝锅炉那一面装泵，只推第二个出口（尾气）。
        let pump = CoverWant::PumpAt {
            pull: false,
            tier: 0,
            outlet: 2,
        };
        s.state
            .industry
            .configure(FURNACE, &cover_item(4, Some(&pump)))
            .unwrap();
        s.feed();
    }
    for _ in 0..300 {
        tend(&mut s, with_boiler);
        s.run(&[100], 1000);
    }
    let coke = s.id("coke");
    let apatite = s.id("dry_apatite");
    let left = s
        .state
        .industry
        .read_machine(FURNACE, |m| m.input.count(apatite))
        .unwrap();
    64 - left
}

#[test]
fn feeding_the_off_gas_to_a_boiler_keeps_the_furnace_running() {
    let (stored, burned) = (smelted(false), smelted(true));
    // 气罐 4000，每炉 800 尾气：不接去处只能开五炉。
    assert_eq!(stored, 20);
    assert!(burned > stored + 16, "{burned}");
}
