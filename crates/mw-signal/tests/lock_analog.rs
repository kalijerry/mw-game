//! 延时元件侧面锁定、比较器背面模拟输入与存档兼容测试。

use mw_signal::{Circuit, Dir, Op, Part};

fn gate(op: Op, dir: Dir, delay: u8) -> Part {
    Part::Gate { op, dir, delay }
}

#[test]
fn side_repeater_and_comparator_lock_delay_but_wire_does_not() {
    let mut c = Circuit::new();
    // 主延时元件在 (1,0,0) 朝东，背面源在 (0,0,0)，左侧锁存延时元件在 (1,0,-1) 朝南，锁源在 (1,0,-2)。
    c.place([0, 0, 0], Some(Part::Source));
    c.place([1, 0, 0], Some(gate(Op::Pass, Dir::East, 1)));
    c.place([1, 0, -2], Some(Part::Source));
    c.place([1, 0, -1], Some(gate(Op::Pass, Dir::South, 1)));
    c.set_source([0, 0, 0], 15);
    c.step();
    c.step();
    assert_eq!(c.level([1, 0, 0]), 15);
    assert!(!c.is_locked([1, 0, 0]));

    // 侧向延时元件拉高，锁定当前输出 15。
    c.set_source([1, 0, -2], 15);
    c.step();
    c.step();
    assert!(c.is_locked([1, 0, 0]));

    // 断开背面源，锁定状态下输出仍保持 15。
    c.set_source([0, 0, 0], 0);
    for _ in 0..4 {
        c.step();
        assert_eq!(c.level([1, 0, 0]), 15);
    }

    // 释放锁定后回落到 0。
    c.set_source([1, 0, -2], 0);
    for _ in 0..3 {
        c.step();
    }
    assert!(!c.is_locked([1, 0, 0]));
    assert_eq!(c.level([1, 0, 0]), 0);

    // 改用比较元件从右侧锁住，同样有效。
    c.place([1, 0, -1], None);
    c.place([1, 0, 1], Some(gate(Op::Compare, Dir::North, 1)));
    c.place([1, 0, 2], Some(Part::Source));
    c.set_source([1, 0, 2], 7);
    c.step();
    c.step();
    assert!(c.is_locked([1, 0, 0]));
    c.set_source([0, 0, 0], 12);
    c.step();
    c.step();
    assert_eq!(c.level([1, 0, 0]), 0);

    // 普通信号线贴侧面不触发锁定。
    c.place([1, 0, 1], Some(Part::Wire { color: 0 }));
    c.step();
    c.step();
    assert!(!c.is_locked([1, 0, 0]));
    assert_eq!(c.level([1, 0, 0]), 12);
}

#[test]
fn compact_shift_register_shifts_bits_across_unlock_pulse() {
    let mut c = Circuit::new();
    c.place([0, 0, 0], Some(Part::Source));
    for x in 1..=3 {
        c.place([x, 0, 0], Some(gate(Op::Pass, Dir::East, 1)));
        c.place([x, 0, -1], Some(gate(Op::Pass, Dir::South, 1)));
        c.place([x, 0, -2], Some(Part::Wire { color: 0 }));
    }
    c.place([0, 0, -2], Some(Part::Source));
    c.set_source([0, 0, -2], 15);
    c.step();
    c.step();
    assert!(c.is_locked([1, 0, 0]) && c.is_locked([2, 0, 0]) && c.is_locked([3, 0, 0]));

    // 注入首位 1，给时钟线一个 1 步低脉冲，依次移位 [15,0,0] -> [0,15,0] -> [0,0,15]。
    let pulse = |c: &mut Circuit, input: u8| {
        c.set_source([0, 0, 0], input);
        c.set_source([0, 0, -2], 0);
        c.step();
        c.set_source([0, 0, -2], 15);
        c.step();
        c.step();
        c.step();
        [c.level([1, 0, 0]), c.level([2, 0, 0]), c.level([3, 0, 0])]
    };
    assert_eq!(pulse(&mut c, 15), [15, 0, 0]);
    assert_eq!(pulse(&mut c, 0), [0, 15, 0]);
    assert_eq!(pulse(&mut c, 0), [0, 0, 15]);
}

#[test]
fn comparator_back_analog_and_save_v3_roundtrip() {
    let mut c = Circuit::new();
    c.place([1, 0, 0], Some(gate(Op::Compare, Dir::East, 1)));
    c.place([1, 0, 1], Some(Part::Source));
    c.place([2, 0, 0], Some(Part::Sink));
    assert!(c.set_back_analog([1, 0, 0], 9));
    assert_eq!(c.back_analog([1, 0, 0]), 9);
    assert!(!c.set_back_analog([1, 0, 1], 5));
    c.step();
    c.step();
    assert_eq!(c.level([2, 0, 0]), 9);

    // 侧向 10 大于背面 9 时比较器输出 0。
    c.set_source([1, 0, 1], 10);
    c.step();
    c.step();
    assert_eq!(c.level([2, 0, 0]), 0);

    // 相减模式下 9 - 4 = 5，并校验存档往返。
    c.place([1, 0, 0], Some(gate(Op::Subtract, Dir::East, 1)));
    assert!(c.set_back_analog([1, 0, 0], 9));
    c.set_source([1, 0, 1], 4);
    c.step();
    c.step();
    assert_eq!(c.level([2, 0, 0]), 5);

    let saved = c.save();
    let restored = Circuit::load(&saved).unwrap();
    assert_eq!(restored.back_analog([1, 0, 0]), 9);
    assert_eq!(restored.level([2, 0, 0]), 5);
}

#[test]
fn locked_delay_short_pulse_discards_stale_wheel_entry_and_matches_chip() {
    use mw_signal::{Chip, Design};
    use std::sync::Arc;

    // 布局：(0,0,0) 数据源 -> (1,0,0) 延时 5 元件朝东 -> (2,0,0) 受控端；
    //       (1,0,-1) 延时 1 锁源朝南 <- (1,0,-2) 锁控制源。
    // t=0 数据 15 入队 t=5；t=1 数据 0 入队 t=6、拉高锁源；t=2 锁生效（cur==0 == goal==0）；
    // 随即撤锁，t=4 解锁，t=5 时已解锁但陈旧的 t=5 脉冲 15 必须已被 gen 递增丢弃。
    let parts = [
        ([0, 0, 0], Part::Source),
        ([1, 0, 0], gate(Op::Pass, Dir::East, 5)),
        ([2, 0, 0], Part::Sink),
        ([1, 0, -2], Part::Source),
        ([1, 0, -1], gate(Op::Pass, Dir::South, 1)),
    ];
    let mut c = Circuit::new();
    for (cell, part) in parts {
        c.place(cell, Some(part));
    }
    let design = Arc::new(Design::compile(&parts).unwrap());
    let mut chip = Chip::new(design);
    let set_data = |c: &mut Circuit, chip: &mut Chip, v: u8| {
        c.set_source([0, 0, 0], v);
        chip.set_input(0, v);
    };
    let set_lock = |c: &mut Circuit, chip: &mut Chip, v: u8| {
        c.set_source([1, 0, -2], v);
        chip.set_input(1, v);
    };

    // t=0: 数据 15 入队 t=5
    set_data(&mut c, &mut chip, 15);
    c.step();
    chip.run(1);
    // t=1: 数据 0 入队 t=6，锁源拉高（t=2 到达锁端）
    set_data(&mut c, &mut chip, 0);
    set_lock(&mut c, &mut chip, 15);
    c.step();
    chip.run(1);
    // t=2: 侧锁生效（此刻 cur==0 == goal==0）
    c.step();
    chip.run(1);
    assert!(c.is_locked([1, 0, 0]));
    // 撤锁：t=3 锁端仍高，t=4 解锁，t=5 若未递增 gen 将误放行 15。
    set_lock(&mut c, &mut chip, 0);
    c.step();
    chip.run(1);
    c.step();
    chip.run(1);
    assert!(!c.is_locked([1, 0, 0]));
    for tick in 5..=8 {
        c.step();
        chip.run(1);
        assert_eq!(c.level([1, 0, 0]), 0, "sparse leaked at tick {tick}");
        assert_eq!(c.level([2, 0, 0]), 0, "sink leaked at tick {tick}");
        assert_eq!(chip.output(0), 0, "chip leaked at tick {tick}");
    }
}
