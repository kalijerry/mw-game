//! 束流大厅端到端：束线接通的终端才开工，拆一段管道就停。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::{BlockPos, Coord};

const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const WATER: BlockPos = BlockPos::new(1, 2, 4);
const OUT: BlockPos = BlockPos::new(1, 2, 8);
const SOURCE: BlockPos = BlockPos::new(3, 2, 7);
const PIPE: BlockPos = BlockPos::new(3, 2, 4);

/// 终端在北头，束线从它往南接。`far` 是厂房的对角。
fn frame(hall: &mut Hall, terminal: &str, far: BlockPos) {
    let device = format!("{terminal}+plant_control+plant_power");
    hall.line_up(&[&device]);
    hall.put(BlockPos::new(2, 2, 6), "plant_power");
    hall.shell(far, &["plant_wall"]);
    hall.put(IN, "port_item_in");
    hall.put(WATER, "port_fluid_in_t4");
    hall.put(OUT, "port_item_out");
    for y in [2, 4] {
        hall.put(BlockPos::new(far.x, y, 5), "port_energy_t7");
        hall.put(BlockPos::new(far.x + 1, y, 5), "cable_t7");
        hall.put(BlockPos::new(far.x + 2, y, 5), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_beam");
}

fn close(hall: &mut Hall) {
    hall.flush();
    hall.run(3_000);
}

/// 离子注入：管道、加速腔、聚焦磁铁、质子源，一条直线。
fn build(hall: &mut Hall) {
    frame(hall, "beam_implanter", BlockPos::new(14, 7, 12));
    hall.put(PIPE, "beam_pipe");
    hall.put(BlockPos::new(3, 2, 5), "beam_cavity");
    hall.put(BlockPos::new(3, 2, 6), "beam_quad");
    hall.put(SOURCE, "beam_source_proton");
    hall.put(BlockPos::new(5, 2, 7), "plant_pump");
    close(hall);
}

/// 同位素：八个腔的直线，每四个腔一块聚焦磁铁。
fn build_long(hall: &mut Hall) {
    frame(hall, "beam_isotope", BlockPos::new(14, 7, 18));
    for (z, part) in (4..).zip("qccccqcccc".chars()) {
        let name = if part == 'q' {
            "beam_quad"
        } else {
            "beam_cavity"
        };
        hall.put(BlockPos::new(3, 2, z), name);
    }
    hall.put(BlockPos::new(3, 2, 14), "beam_source_proton");
    for z in [6, 9, 12] {
        hall.put(BlockPos::new(5, 2, z), "plant_pump");
        hall.put(BlockPos::new(5, 2, z + 1), "plant_power");
    }
    close(hall);
}

/// 储存环：源贴着岔口 (3,6)，束向东绕一个折角环从南边回来，向北引到终端。
/// 五块超导弯转磁铁、直边至少三段；部件的配电和泵组叠在束线上方。
fn build_ring(hall: &mut Hall, terminal: &str, source: &str) {
    frame(hall, terminal, BlockPos::new(14, 7, 18));
    for z in [4, 5] {
        hall.put(BlockPos::new(3, 2, z), "beam_pipe");
    }
    hall.put(BlockPos::new(3, 2, 6), "beam_junction");
    hall.put(BlockPos::new(2, 2, 6), source);
    hall.put(BlockPos::new(2, 3, 6), "plant_power");
    let corners = [(3, 6), (11, 6), (11, 14), (7, 14), (7, 10), (3, 10), (3, 6)];
    let mut straight = ["quad", "cavity", "pipe"].into_iter().cycle();
    let mut at: (Coord, Coord) = corners[0];
    for &corner in &corners[1..] {
        let step = |from: Coord, to: Coord| (to - from).signum();
        loop {
            at = (at.0 + step(at.0, corner.0), at.1 + step(at.1, corner.1));
            if at == corners[0] {
                break;
            }
            let bend = at == corner;
            let part = if bend {
                "bend_t2"
            } else {
                straight.next().unwrap()
            };
            let (x, z) = at;
            hall.put(BlockPos::new(x, 2, z), &format!("beam_{part}"));
            hall.put(BlockPos::new(x, 3, z), "plant_power");
            if part == "cavity" {
                hall.put(BlockPos::new(x, 4, z), "plant_pump");
            }
            if bend {
                break;
            }
        }
    }
    close(hall);
}

fn insert(hall: &mut Hall, key: &str, n: u32) {
    let id = hall.item(key);
    let put = |m: &mut Machine| m.input.insert(id, n);
    assert_eq!(hall.state.industry.with_machine(IN, put), Some(n), "{key}");
}

fn water(hall: &mut Hall) {
    let water = hall
        .state
        .industry
        .shop
        .fluid_id("distilled_water")
        .unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(water, 4_000);
    assert_eq!(
        hall.state.industry.with_machine(WATER, fill),
        Some(Ok(4_000))
    );
}

fn feed(hall: &mut Hall) {
    insert(hall, "wafer_clean", 8);
    water(hall);
}

fn count(hall: &mut Hall, key: &str) -> u32 {
    let id = hall.item(key);
    let read = |m: &mut Machine| m.output.count(id);
    hall.state.industry.with_machine(OUT, read).unwrap()
}

fn doped(hall: &mut Hall) -> u32 {
    count(hall, "wafer_doped")
}

/// 建好、上料、开够时间，出料口里应当有 `want`。
fn makes(hall: &mut Hall, inputs: &[(&str, u32)], want: (&str, u32)) {
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    for &(key, n) in inputs {
        insert(hall, key, n);
    }
    water(hall);
    hall.run(60_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(count(hall, want.0), want.1, "{view:?}");
}

#[test]
fn a_long_line_makes_isotopes() {
    let mut hall = Hall::open(None);
    build_long(&mut hall);
    makes(&mut hall, &[("decay_pellet_spent", 1)], ("decay_pellet", 1));
}

#[test]
fn an_electron_ring_exposes_wafers() {
    let mut hall = Hall::open(None);
    build_ring(&mut hall, "beam_lithography", "beam_source_electron");
    let inputs = [("wafer_filmed", 4), ("photomask", 1)];
    makes(&mut hall, &inputs, ("wafer_g4", 4));
}

#[test]
fn a_proton_ring_screens_blades() {
    let mut hall = Hall::open(None);
    build_ring(&mut hall, "beam_radiography", "beam_source_proton");
    let inputs = [("cast_blade", 8), ("alumina", 16)];
    makes(&mut hall, &inputs, ("turbine_blade", 8));
}

#[test]
fn a_terminal_works_only_while_the_line_reaches_it() {
    let mut hall = Hall::open(None);
    build(&mut hall);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    let beam = hall.state.beam_view(hall.at(SOURCE)).unwrap();
    assert_eq!(beam, vec![Ok(1000)]);

    hall.put(PIPE, "plant_wall");
    hall.flush();
    feed(&mut hall);
    hall.run(30_000);
    assert_eq!(doped(&mut hall), 0);

    hall.put(PIPE, "beam_pipe");
    hall.flush();
    hall.run(30_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(doped(&mut hall), 8, "{view:?}");
}
