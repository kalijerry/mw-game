//! 封装厂区四栋车间图纸的端到端测试：单栋出货核对，以及引线框→贴片键合→塑封测试与先进封装的整厂接力。

mod hall_kit;
mod print_hall;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;
use print_hall::{cells, raise, stock};

/// 往图纸的流体进料口灌满所需流体。
fn pour(hall: &mut Hall, id: &str, key: &str, ml: u32) {
    let ports = cells(id, "port_fluid_in_");
    assert!(!ports.is_empty(), "{id} 没有流体进料口");
    let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
    assert_eq!(
        hall.state.industry.with_machine(ports[0], fill),
        Some(Ok(ml))
    );
}

/// 统计所有出料口某样物品的总数。
fn total_out(hall: &Hall, outs: &[BlockPos], key: &str) -> u32 {
    outs.iter().map(|&out| hall.output(out, key)).sum()
}

/// 取出全部出料口中某样物品的总数。
fn drain_out(hall: &mut Hall, outs: &[BlockPos], key: &str) -> u32 {
    let item = hall.item(key);
    let mut took = 0;
    for &out in outs {
        let take = |m: &mut Machine| m.output.extract(item, u32::MAX);
        took += hall.state.industry.with_machine(out, take).unwrap_or(0);
    }
    took
}

/// 引线框冲压车间：4 块铜板冲出 32 枚引线框。
#[test]
fn frame_hall_stamps_lead_frames() {
    let (mut hall, ins, outs) = raise("pack_frame_hall");
    stock(&mut hall, &ins, &[("copper_plate", 4)]);
    hall.run(120_000);
    assert_eq!(total_out(&hall, &outs, "lead_frame"), 32);
}

/// 贴片键合车间：4 枚裸片、4 枚引线框、1 卷铜线和 20 毫升焊锡，做出 4 枚键合件；贴片半成品不外流。
#[test]
fn bond_hall_mounts_and_wires_dies() {
    let (mut hall, ins, outs) = raise("pack_bond_hall");
    pour(&mut hall, "pack_bond_hall", "molten_tin", 200);
    stock(
        &mut hall,
        &ins,
        &[("chip_g2", 4), ("lead_frame", 4), ("wire", 1)],
    );
    hall.run(80_000);
    assert_eq!(total_out(&hall, &outs, "ic_wired"), 4);
    assert_eq!(total_out(&hall, &outs, "ic_mounted"), 0);
}

/// 塑封测试车间：8 枚键合件、1 份细沙和 100 毫升石脑油，做出 8 枚二代成品芯片；塑封半成品不外流。
#[test]
fn mold_hall_seals_and_tests_chips() {
    let (mut hall, ins, outs) = raise("pack_mold_hall");
    pour(&mut hall, "pack_mold_hall", "naphtha", 500);
    stock(&mut hall, &ins, &[("ic_wired", 8), ("sand", 1)]);
    hall.run(80_000);
    assert_eq!(total_out(&hall, &outs, "ic_g2"), 8);
    assert_eq!(total_out(&hall, &outs, "ic_molded"), 0);
}

/// 先进封装车间：同时做三代翻面封装和四代叠装封装，两种成品芯片各出 4 枚。
#[test]
fn stack_hall_builds_third_and_fourth_gen_chips() {
    let (mut hall, ins, outs) = raise("pack_stack_hall");
    pour(&mut hall, "pack_stack_hall", "molten_tin", 500);
    stock(
        &mut hall,
        &ins,
        &[("chip_g3", 4), ("chip_g4", 8), ("lead_frame", 8)],
    );
    hall.run(100_000);
    assert_eq!(total_out(&hall, &outs, "ic_g3"), 4);
    assert_eq!(total_out(&hall, &outs, "ic_g4"), 4);
}

/// 整厂接力：冲压出的引线框分送贴片键合和先进封装，键合件再送进塑封测试，最终产出二、三、四代芯片。
#[test]
fn four_halls_relay_copper_and_dies_into_all_chip_gens() {
    let (mut frame, f_in, f_out) = raise("pack_frame_hall");
    stock(&mut frame, &f_in, &[("copper_plate", 2)]);
    frame.run(120_000);
    let frames = drain_out(&mut frame, &f_out, "lead_frame");
    assert_eq!(frames, 16);

    let (mut bond, b_in, b_out) = raise("pack_bond_hall");
    pour(&mut bond, "pack_bond_hall", "molten_tin", 200);
    stock(
        &mut bond,
        &b_in,
        &[("chip_g2", 8), ("lead_frame", 8), ("wire", 2)],
    );
    bond.run(80_000);
    let wired = drain_out(&mut bond, &b_out, "ic_wired");
    assert_eq!(wired, 8);
    assert_eq!(total_out(&bond, &b_out, "ic_mounted"), 0);

    let (mut mold, m_in, m_out) = raise("pack_mold_hall");
    pour(&mut mold, "pack_mold_hall", "naphtha", 500);
    stock(&mut mold, &m_in, &[("ic_wired", wired), ("sand", 1)]);
    mold.run(80_000);
    assert_eq!(total_out(&mold, &m_out, "ic_g2"), 8);
    assert_eq!(total_out(&mold, &m_out, "ic_molded"), 0);

    let (mut stack, s_in, s_out) = raise("pack_stack_hall");
    pour(&mut stack, "pack_stack_hall", "molten_tin", 500);
    stock(
        &mut stack,
        &s_in,
        &[("chip_g3", 4), ("chip_g4", 8), ("lead_frame", frames - 8)],
    );
    stack.run(100_000);
    assert_eq!(total_out(&stack, &s_out, "ic_g3"), 4);
    assert_eq!(total_out(&stack, &s_out, "ic_g4"), 4);
}
