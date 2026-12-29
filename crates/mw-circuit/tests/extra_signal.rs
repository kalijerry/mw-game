//! 扩展信号电路端到端规则测试：比较器容器/隔块读数、铜灯 T 触发器、测重压力板、
//! 绊线 40 格配对、陷阱箱、铁门信号控制、振动无线感应与共鸣晶块转发、以及 v4 存档往返。

use mw_circuit::{
    register_blocks, register_extra_signal_blocks, register_piston_blocks, Gate, Piece, Site,
    Switch, VibrationKind, STEP_MS,
};
use mw_world::{BlockRegistry, Registry};
use std::collections::BTreeSet;

fn advance(site: &mut Site, steps: u64, living: &[mw_circuit::Cell]) {
    let base = site.now_ms().unwrap_or(0);
    for i in 1..=steps {
        site.advance(base + i * STEP_MS, living);
    }
}

#[test]
fn extra_signal_blocks_register_at_tail_without_duplicating() {
    let mut reg = Registry::new();
    register_blocks(&mut reg).unwrap();
    register_piston_blocks(&mut reg).unwrap();
    let before = reg.len();
    register_extra_signal_blocks(&mut reg).unwrap();
    let after = reg.len();
    assert!(after > before);
    for name in [
        "base:signal_block",
        "base:copper_bulb",
        "base:copper_bulb_oxidized_on",
        "base:pressure_plate_stone",
        "base:pressure_plate_light",
        "base:pressure_plate_heavy",
        "base:tripwire_hook",
        "base:tripwire",
        "base:trapped_chest",
        "base:iron_door_lower_closed",
        "base:iron_trapdoor_open",
        "base:vibration_sensor",
        "base:tuned_vibration_sensor",
        "base:signal_resonance_crystal",
    ] {
        assert!(reg.lookup(name).is_some(), "missing {name}");
    }
    // 幂等重复调用不增加编号。
    register_extra_signal_blocks(&mut reg).unwrap();
    assert_eq!(reg.len(), after);
}

#[test]
fn comparator_reads_behind_solid_block_and_copper_bulb_toggles_on_rising_edge() {
    let mut site = Site::new();
    // 比较元件在 (2,0,0) 正面朝西(3)，即背面朝西(-x)读取 (1,0,0) 实心块后的 (0,0,0) 铜灯。
    site.edit(
        [2, 0, 0],
        Some(Piece::Gate(Gate::Compare, mw_circuit::Look::Off, 3)),
    );
    site.edit([3, 0, 0], Some(Piece::Wire(0)));
    site.edit(
        [0, 0, 0],
        Some(Piece::CopperBulb {
            tier: 0,
            lit: false,
        }),
    );
    site.edit([0, 0, -1], Some(Piece::Switch(Switch::Lever, false)));
    site.advance(0, &[]);

    // 铜灯初始灭，读数 0。
    site.update_comparators(|c| c == [1, 0, 0], |c| (c == [0, 0, 0]).then_some(0));
    advance(&mut site, 3, &[]);
    assert_eq!(site.level([3, 0, 0]), 0);

    // 第一次上升沿：铜灯翻转点亮（15），比较器隔着实心块读到 15。
    site.edit([0, 0, -1], Some(Piece::Switch(Switch::Lever, true)));
    advance(&mut site, 2, &[]);
    assert_eq!(site.signal_probe([0, 0, 0]).unwrap().bulb, Some((true, 15)));
    let bulb_lvl = site.signal_probe([0, 0, 0]).unwrap().bulb.unwrap().1;
    site.update_comparators(|c| c == [1, 0, 0], |c| (c == [0, 0, 0]).then_some(bulb_lvl));
    advance(&mut site, 3, &[]);
    assert_eq!(site.level([3, 0, 0]), 15);

    // 下降沿不熄灭铜灯。
    site.edit([0, 0, -1], Some(Piece::Switch(Switch::Lever, false)));
    advance(&mut site, 3, &[]);
    assert_eq!(site.signal_probe([0, 0, 0]).unwrap().bulb, Some((true, 15)));

    // 第二次上升沿：翻转熄灭。
    site.edit([0, 0, -1], Some(Piece::Switch(Switch::Lever, true)));
    advance(&mut site, 2, &[]);
    assert_eq!(site.signal_probe([0, 0, 0]).unwrap().bulb, Some((false, 0)));
}

#[test]
fn tuned_vibration_sensor_wool_damping_and_resonance_crystal_forward() {
    let mut site = Site::new();
    // 调谐振动传感器在 (0,0,0) 朝北(0)，左侧 (-1,0,0) 输入频率 6 的信号源（通过陷阱箱人数=6）。
    site.edit(
        [0, 0, 0],
        Some(Piece::TunedVibrationSensor {
            on: false,
            front: 0,
        }),
    );
    site.edit([-1, 0, 0], Some(Piece::TrappedChest));
    site.set_trapped_chest_openers([-1, 0, 0], 6);
    // 共鸣晶块贴在传感器上方 (0,1,0)，再远处的普通振动传感器在 (0,1,6)。
    site.edit([0, 1, 0], Some(Piece::ResonanceCrystal));
    site.edit([0, 1, 6], Some(Piece::VibrationSensor { on: false }));
    site.advance(0, &[]);
    advance(&mut site, 2, &[]);

    // 发出不匹配频率（频率 9），调谐传感器不触发。
    site.emit_vibration([4, 0, 0], VibrationKind::PlaceBlock.frequency(), |_| false);
    advance(&mut site, 2, &[]);
    assert_eq!(site.level([0, 0, 0]), 0);

    // 中间有布块/羊毛墙时，匹配频率 6 也被隔绝。
    site.emit_vibration([4, 0, 0], VibrationKind::ProjectileHit.frequency(), |c| {
        c == [2, 0, 0]
    });
    advance(&mut site, 2, &[]);
    assert_eq!(site.level([0, 0, 0]), 0);

    // 移除羊毛隔音后，频率 6 命中调谐传感器并经共鸣晶块转发至 (0,1,6)。
    site.emit_vibration([4, 0, 0], VibrationKind::ProjectileHit.frequency(), |_| {
        false
    });
    advance(&mut site, 2, &[]);
    assert_eq!(site.level([0, 0, 0]), 6);
    assert_eq!(site.level([0, 1, 6]), 6);
    assert_eq!(
        site.signal_probe([0, 0, 0]).unwrap().vibration_freq,
        Some(6)
    );
    assert_eq!(site.signal_probe([0, 0, 0]).unwrap().tuned_filter, Some(6));

    // 存档 v4 往返保留振动与陷阱箱状态。
    let bytes = site.save().expect("non-empty save");
    let loaded = Site::load(&bytes).unwrap();
    assert_eq!(loaded.level([0, 0, 0]), 6);
    assert_eq!(
        loaded.signal_probe([0, 0, 0]).unwrap().vibration_freq,
        Some(6)
    );
}

#[test]
fn weighted_plates_and_tripwire_output_expected_strengths() {
    let mut site = Site::new();
    site.edit(
        [0, 0, 0],
        Some(Piece::ExtraPlate {
            kind: mw_circuit::PlateKind::Stone,
            on: false,
        }),
    );
    site.edit(
        [2, 0, 0],
        Some(Piece::ExtraPlate {
            kind: mw_circuit::PlateKind::Light,
            on: false,
        }),
    );
    site.edit(
        [4, 0, 0],
        Some(Piece::ExtraPlate {
            kind: mw_circuit::PlateKind::Heavy,
            on: false,
        }),
    );
    site.advance(0, &[]);
    let drops_12 = vec![[2, 0, 0]; 5]
        .into_iter()
        .chain(vec![[4, 0, 0]; 11])
        .collect::<Vec<_>>();
    // 只有掉落物时石板不触发，轻板=5，重板=ceil(11/10)=2。
    site.update_extra_plates(&[], &drops_12);
    advance(&mut site, 2, &[]);
    assert_eq!(site.level([0, 0, 0]), 0);
    assert_eq!(site.level([2, 0, 0]), 5);
    assert_eq!(site.level([4, 0, 0]), 2);

    // 绊线钩配对触发。
    site.edit(
        [0, 0, 2],
        Some(Piece::TripwireHook {
            on: false,
            front: 1,
        }),
    );
    site.edit([1, 0, 2], Some(Piece::Tripwire { on: false }));
    site.edit([2, 0, 2], Some(Piece::Tripwire { on: false }));
    site.edit(
        [3, 0, 2],
        Some(Piece::TripwireHook {
            on: false,
            front: 3,
        }),
    );
    site.update_tripwires(&BTreeSet::from([[1, 0, 2]]));
    advance(&mut site, 2, &[]);
    assert_eq!(site.level([0, 0, 2]), 15);
    assert_eq!(site.level([3, 0, 2]), 15);
}
