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
