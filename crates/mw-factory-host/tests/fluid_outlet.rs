//! 电解机和空分机同时接出两种气体，存档、换罐和放空都要保持流体账目一致。
mod cover_common;

use cover_common::{Mem, Site};
use mw_mod_factory::{cover_item, parse_cover, CoverWant};
use mw_world::{BlockPos, BlockRegistry, AIR};

const SOURCE: BlockPos = BlockPos::new(6, 4, 6);
const PIPE: BlockPos = BlockPos::new(7, 4, 6);
const OXYGEN: BlockPos = BlockPos::new(8, 4, 6);
const OTHER: BlockPos = BlockPos::new(6, 4, 7);
const PORT: &str = "base:port_fluid_in_t1";

fn place(s: &mut Site, pos: BlockPos, block: &str) {
    s.world.set_block(pos, s.reg.lookup(block).unwrap());
}

fn fluid(name: &str) -> u32 {
    mw_content::chem_fluid_id(name).unwrap()
}

fn fill(s: &mut Site, pos: BlockPos, output: Option<usize>, gas: &str, ml: u32) {
    let kind = fluid(gas);
    let filled = s
        .state
        .industry
        .with_machine(pos, |m| {
            let tank = match output {
                Some(index) => &m.tanks_out[index],
                None => &m.tanks_in[0],
            };
            tank.write().unwrap().fill(kind, ml).unwrap()
        })
        .unwrap();
    assert_eq!(filled, ml);
}

fn source(s: &Site) -> [u32; 2] {
    s.state
        .industry
        .read_machine(SOURCE, |m| {
            [0, 1].map(|i| m.tanks_out[i].read().unwrap().amount())
        })
        .unwrap()
}

fn contents(s: &Site, pos: BlockPos) -> Option<(u32, u32)> {
    s.state
        .industry
        .read_machine(pos, |m| m.tanks_in[0].read().unwrap().contents())
        .unwrap()
}

fn pump(s: &mut Site, pos: BlockPos, face: u8, pull: bool, outlet: u8) {
    let want = if outlet == 1 {
        CoverWant::Pump { pull, tier: 0 }
    } else {
        CoverWant::PumpAt {
            pull,
            tier: 0,
            outlet,
        }
    };
    let text = cover_item(face, Some(&want));
    assert_eq!(parse_cover(&text).unwrap().want, Some(want));
    s.state.industry.configure(pos, &text).unwrap();
    s.feed();
}

fn site(machine: &str, first: &str) -> Site {
    let mut s = Site::open();
    place(&mut s, SOURCE, machine);
    place(&mut s, OXYGEN, PORT);
    place(&mut s, OTHER, PORT);
    s.feed();
    fill(&mut s, SOURCE, Some(0), first, 1000);
    fill(&mut s, SOURCE, Some(1), "oxygen", 1000);
    s
}

#[test]
fn adjacent_pumps_push_or_pull_only_the_selected_output() {
    assert!(parse_cover("cover:0:pump_at:push:0:0").is_none());
    for pull in [false, true] {
        let mut s = site("base:air_separator_t2", "nitrogen");
        place(&mut s, PIPE, PORT);
        s.feed();
        pump(&mut s, SOURCE, 4, false, 1);
        if pull {
            pump(&mut s, PIPE, 1, true, 2);
        } else {
            pump(&mut s, SOURCE, 0, false, 2);
        }
        fill(&mut s, PIPE, None, "oxygen", 1950);
        s.run(&[13, 83, 250], 500);
        assert_eq!(contents(&s, OTHER), Some((fluid("nitrogen"), 500)));
        assert_eq!(contents(&s, PIPE), Some((fluid("oxygen"), 2000)));
        assert_eq!(source(&s), [500, 950]);
    }
}

#[test]
fn both_gases_flow_without_changing_the_first_outlet_or_creating_volume() {
    for steps in [&[50][..], &[271, 3, 127][..]] {
        let mut s = site("base:electrolyzer_t1", "hydrogen");
        pump(&mut s, SOURCE, 4, false, 1);
        pump(&mut s, SOURCE, 0, false, 2);
        place(&mut s, PIPE, "base:fluid_pipe_t0");
        s.feed();
        s.run(steps, 500);
        let in_pipe = s.state.industry.fluid_pipes().in_transit();
        let (gas, ml) = contents(&s, OXYGEN).unwrap();
        assert_eq!(gas, fluid("oxygen"));
        assert!(in_pipe > 0 && ml > 0);
        assert_eq!(source(&s), [500, 1000 - ml - in_pipe]);
        assert_eq!(contents(&s, OTHER), Some((fluid("hydrogen"), 500)));
        if steps.len() == 1 {
            pump(&mut s, SOURCE, 0, false, 1);
        } else {
            s.world.set_block(PIPE, AIR);
            s.feed();
        }
        assert_eq!(s.state.industry.fluid_pipes().in_transit(), 0);
        assert_eq!(source(&s), [500, 1000 - ml]);
    }
}

#[test]
fn no_wrong_gas_or_excess_intake_and_outlet_edits_rebuild_a_live_pipe() {
    let mut s = site("base:electrolyzer_t1", "hydrogen");
    place(&mut s, PIPE, "base:fluid_pipe_t0");
    s.feed();
    pump(&mut s, SOURCE, 0, false, 2);
    fill(&mut s, OXYGEN, None, "hydrogen", 1950);
    s.run(&[100], 500);
    assert_eq!(source(&s), [1000, 1000]);
    assert_eq!(s.state.industry.fluid_pipes().in_transit(), 0);
    pump(&mut s, SOURCE, 0, false, 3);
    s.run(&[250], 500);
    assert_eq!(source(&s), [1000, 1000], "不存在的罐不能改抽 1 号");
    pump(&mut s, SOURCE, 0, false, 1);
    s.run(&[50], 100);
    assert_eq!(contents(&s, OXYGEN), Some((fluid("hydrogen"), 2000)));
    assert!(source(&s)[0] < 1000);
    pump(&mut s, SOURCE, 0, false, 2);
    assert_eq!(source(&s), [950, 1000], "换罐时退回原来的输出罐");
    s.run(&[100], 250);
    assert_eq!(source(&s), [950, 1000]);
}

#[test]
fn a_saved_pump_selects_the_same_outlet_and_deducts_in_flight_volume() {
    let mut s = site("base:electrolyzer_t1", "hydrogen");
    pump(&mut s, SOURCE, 0, false, 2);
    let mut save = Mem::default();
    s.state.industry.save_transit(&mut save).unwrap();
    let mut back = site("base:electrolyzer_t1", "hydrogen");
    back.state.industry.load_transit(&mut save).unwrap();
    fill(&mut back, OXYGEN, None, "oxygen", 1937);
    place(&mut back, PIPE, "base:fluid_pipe_t0");
    back.feed();
    back.run(&[250], 1000);
    assert_eq!(source(&back), [1000, 937]);
    assert_eq!(contents(&back, OXYGEN), Some((fluid("oxygen"), 2000)));
    assert_eq!(back.state.industry.fluid_pipes().in_transit(), 0);
}

#[test]
fn oxygen_relief_is_off_until_explicitly_enabled() {
    let mut s = site("base:electrolyzer_t1", "hydrogen");
    place(&mut s, PIPE, "base:steam_relief_valve_t0");
    s.feed();
    pump(&mut s, SOURCE, 0, false, 2);
    s.run(&[250], 3500);
    assert_eq!(source(&s), [1000, 0]);
    assert_eq!(contents(&s, PIPE), Some((fluid("oxygen"), 1000)));
    let open = cover_item(3, Some(&CoverWant::Switch(0)));
    s.state.industry.configure(PIPE, &open).unwrap();
    s.feed();
    s.run(&[250], 4000);
    assert_eq!(contents(&s, PIPE), None);
    fill(&mut s, PIPE, None, "water", 1000);
    s.run(&[250], 4000);
    assert_eq!(contents(&s, PIPE), Some((fluid("water"), 1000)));
}

#[test]
fn loading_an_occupied_pipe_keeps_its_selected_source_and_contents() {
    let mut old = site("base:electrolyzer_t1", "hydrogen");
    pump(&mut old, SOURCE, 0, false, 2);
    place(&mut old, PIPE, "base:fluid_pipe_t0");
    old.feed();
    old.run(&[50], 100);
    let mut save = Mem::default();
    old.state.industry.save_transit(&mut save).unwrap();
    let sent = 1000 - source(&old)[1];
    let in_pipe = old.state.industry.fluid_pipes().in_transit();
    assert!(in_pipe > 0 && sent > in_pipe);

    // 管线存档不含两端的机器库存，先分别还原源罐与接收端。
    let mut back = site("base:electrolyzer_t1", "hydrogen");
    back.state
        .industry
        .with_machine(SOURCE, |m| {
            m.tanks_out[1].write().unwrap().drain(sent).unwrap();
        })
        .unwrap();
    fill(&mut back, OXYGEN, None, "oxygen", sent - in_pipe);
    back.state.industry.load_transit(&mut save).unwrap();
    place(&mut back, PIPE, "base:fluid_pipe_t0");
    back.feed();
    assert_eq!(back.state.industry.fluid_pipes().in_transit(), in_pipe);
    old.run(&[50], 400);
    back.run(&[137, 263], 400);
    assert_eq!(source(&old), source(&back));
    assert_eq!(contents(&old, OXYGEN), contents(&back, OXYGEN));
    let in_pipe = back.state.industry.fluid_pipes().in_transit();
    assert_eq!(
        source(&back)[1] + in_pipe + contents(&back, OXYGEN).unwrap().1,
        1000
    );
}

/// 每批电解 1,000 毫升水得氢 800、氧 200。连续 12 批会超过原来第 10 批的满罐点。
#[test]
fn powered_electrolysis_keeps_running_past_ten_batches() {
    let mut s = Site::open();
    let generator = SOURCE.offset([-2, 0, 0]);
    place(&mut s, generator, "base:generator");
    place(&mut s, SOURCE.offset([-1, 0, 0]), "base:cable");
    place(&mut s, SOURCE, "base:electrolyzer_t1");
    place(&mut s, PIPE, "base:fluid_pipe_t0");
    place(&mut s, OXYGEN, "base:steam_relief_valve_t0");
    place(&mut s, OTHER, "base:tank");
    s.feed();
    assert_eq!(s.state.industry.add_fuel(generator, "coal", 2), 2);
    pump(&mut s, SOURCE, 4, false, 1);
    pump(&mut s, SOURCE, 0, false, 2);
    for _ in 0..3 {
        fill(&mut s, SOURCE, None, "water", 4000);
        s.run(&[1000], 18_000);
    }
    let hydrogen = s.chests.tanks().tank_at(&s.world, OTHER).unwrap();
    assert_eq!(
        hydrogen.read().unwrap().contents(),
        Some((fluid("hydrogen"), 9600))
    );
    assert_eq!(contents(&s, OXYGEN), Some((fluid("oxygen"), 2400)));
    assert_eq!(source(&s), [0, 0]);
    assert_eq!(s.state.industry.fluid_pipes().in_transit(), 0);
}

/// 一台机器进两种流体：第二根管的接管面贴抽入泵选 2 号罐。
#[test]
fn a_pull_pump_on_the_receiving_face_selects_the_second_input() {
    let mut s = Site::open();
    let target = OXYGEN;
    place(&mut s, SOURCE, "base:electrolyzer_t1");
    place(&mut s, target, "base:foundry_controller_t3");
    s.feed();
    fill(&mut s, SOURCE, Some(1), "oxygen", 1000);
    pump(&mut s, SOURCE, 0, false, 2);
    pump(&mut s, target, 1, true, 2);
    place(&mut s, PIPE, "base:fluid_pipe_t0");
    s.feed();
    s.run(&[50], 3000);
    let tanks = s
        .state
        .industry
        .read_machine(target, |m| {
            [0, 1].map(|i| m.tanks_in[i].read().unwrap().contents())
        })
        .unwrap();
    assert_eq!(tanks[0], None);
    assert_eq!(tanks[1].map(|t| t.0), Some(fluid("oxygen")));
}
