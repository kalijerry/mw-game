//! 区域清理与替换默认护箱集成测试：
//! 默认跳过受保护容器与机器（不耗能、不占空间、不入撤销），显式开启后才允许拆除。
//! 整片移动含受保护容器或机器时直接拒绝，避免复制或丢失内容。

mod support;

use mw_mod_gear::host::{AreaOp, AreaRun, ProtectedKind};
use mw_mod_gear::GearSystem;
use mw_runtime::{Coord, System};
use support::MemArea;

fn setup() -> GearSystem {
    let mut s = GearSystem::empty();
    s.command(0, b"area_build 1 l1").unwrap();
    s
}

fn req(op: AreaOp, c: [[Coord; 3]; 2], block: u32) -> AreaRun {
    AreaRun {
        id: 1,
        op,
        corners: Some(c),
        block,
        budget_ms: 1000,
    }
}

fn seeded_world() -> MemArea {
    let mut w = MemArea::with(10, 1000);
    // (0,0,0) 普通石块，(1,0,0) 容器，(2,0,0) 机器，(3,0,0) 普通石块。
    w.blocks.insert([0, 0, 0], 7);
    w.blocks.insert([1, 0, 0], 12);
    w.blocks.insert([2, 0, 0], 15);
    w.blocks.insert([3, 0, 0], 7);
    w.protected.insert([1, 0, 0], ProtectedKind::Container);
    w.protected.insert([2, 0, 0], ProtectedKind::Machine);
    w
}

const ROW: [[Coord; 3]; 2] = [[0, 0, 0], [3, 0, 0]];

#[test]
fn clear_defaults_to_skipping_containers_and_machines() {
    let (mut s, mut w) = (setup(), seeded_world());
    let out = s
        .area_run_checked(&req(AreaOp::Clear, ROW, 0), false, &mut w)
        .unwrap();
    // 4 格全部扫描，实拆 2 格普通石块，跳过 1 容器 + 1 机器；耗能 2×10 = 20。
    assert_eq!(out.report.done, 4);
    assert_eq!(out.report.changed, 2);
    assert_eq!(out.report.energy_used, 20);
    assert_eq!(out.skipped_containers, 1);
    assert_eq!(out.skipped_machines, 1);
    assert_eq!(out.skipped_protected(), 2);
    assert_eq!(w.blocks.get(&[0, 0, 0]), None);
    assert_eq!(w.blocks.get(&[1, 0, 0]), Some(&12));
    assert_eq!(w.blocks.get(&[2, 0, 0]), Some(&15));
    assert_eq!(w.blocks.get(&[3, 0, 0]), None);
    assert_eq!(w.energy, 980);
    assert_eq!(w.bag.get(&12), None);
    assert_eq!(w.bag.get(&15), None);
    assert_eq!(w.bag[&7], 12);
    // 撤销只还原被拆的 2 格石块。
    assert_eq!(s.area_undo(&mut w), Ok(2));
    assert_eq!(w.blocks.get(&[0, 0, 0]), Some(&7));
    assert_eq!(w.blocks.get(&[3, 0, 0]), Some(&7));
    assert_eq!(w.blocks.get(&[1, 0, 0]), Some(&12));
    assert_eq!(w.blocks.get(&[2, 0, 0]), Some(&15));
}

#[test]
fn clear_with_explicit_override_removes_protected_cells_and_can_undo() {
    let (mut s, mut w) = (setup(), seeded_world());
    let out = s
        .area_run_checked(&req(AreaOp::Clear, ROW, 0), true, &mut w)
        .unwrap();
    assert_eq!(out.report.done, 4);
    assert_eq!(out.report.changed, 4);
    assert_eq!(out.report.energy_used, 40);
    assert_eq!(out.skipped_protected(), 0);
    assert!(w.blocks.is_empty());
    assert_eq!(w.bag.get(&12), Some(&1));
    assert_eq!(w.bag.get(&15), Some(&1));
    assert_eq!(s.area_undo(&mut w), Ok(4));
    assert_eq!(w.blocks.get(&[1, 0, 0]), Some(&12));
    assert_eq!(w.blocks.get(&[2, 0, 0]), Some(&15));
}

#[test]
fn replace_also_protects_containers_and_machines_by_default() {
    let (mut s, mut w) = (setup(), seeded_world());
    w.bag.insert(9, 10);
    let out = s
        .area_run_checked(&req(AreaOp::Replace, ROW, 9), false, &mut w)
        .unwrap();
    assert_eq!(out.report.done, 4);
    assert_eq!(out.report.changed, 2);
    assert_eq!(out.skipped_containers, 1);
    assert_eq!(out.skipped_machines, 1);
    assert_eq!(w.blocks.get(&[0, 0, 0]), Some(&9));
    assert_eq!(w.blocks.get(&[3, 0, 0]), Some(&9));
    assert_eq!(w.blocks.get(&[1, 0, 0]), Some(&12));
    assert_eq!(w.blocks.get(&[2, 0, 0]), Some(&15));

    // 默认 `area_run` 与 `allow_protected = false` 等价。
    let mut w2 = seeded_world();
    let r = s.area_run(&req(AreaOp::Clear, ROW, 0), &mut w2).unwrap();
    assert_eq!(r.changed, 2);
    assert_eq!(w2.blocks.get(&[1, 0, 0]), Some(&12));
    assert_eq!(w2.blocks.get(&[2, 0, 0]), Some(&15));

    // 显式开启 allow_protected = true 时，容器与机器也会被替换。
    let mut w3 = seeded_world();
    w3.bag.insert(9, 10);
    let out3 = s
        .area_run_checked(&req(AreaOp::Replace, ROW, 9), true, &mut w3)
        .unwrap();
    assert_eq!(out3.report.changed, 4);
    assert_eq!(out3.skipped_protected(), 0);
    assert_eq!(w3.blocks.get(&[1, 0, 0]), Some(&9));
    assert_eq!(w3.blocks.get(&[2, 0, 0]), Some(&9));
}

#[test]
fn all_protected_clear_spends_no_energy_and_pushes_no_undo() {
    let (mut s, mut w) = (setup(), seeded_world());
    let box_only = [[1, 0, 0], [2, 0, 0]];
    let out = s
        .area_run_checked(&req(AreaOp::Clear, box_only, 0), false, &mut w)
        .unwrap();
    assert_eq!(out.report.changed, 0);
    assert_eq!(out.report.energy_used, 0);
    assert_eq!(out.skipped_protected(), 2);
    assert_eq!(w.energy, 1000);
    assert_eq!(s.snapshot().later.area.undo_depth, 0);
}

#[test]
fn area_move_rejects_protected_selection_without_mutation() {
    let (mut s, mut w) = (setup(), seeded_world());
    let before_blocks = w.blocks.clone();
    let before_bag = w.bag.clone();
    let res = s.area_move(1, Some(ROW), [0, 0, 5], 1000, &mut w);
    assert!(res.is_err());
    assert_eq!(w.blocks, before_blocks);
    assert_eq!(w.bag, before_bag);
    assert_eq!(w.energy, 1000);
    assert_eq!(s.snapshot().later.area.undo_depth, 0);
    assert_eq!(s.snapshot().later.area.clip_dims, None);
}
