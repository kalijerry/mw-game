//! 预期都是手算的，不从实现抄。

use mw_quantum::{
    plan, Block, Distance, Event, Machine, Rig, Runner, Task, CALIBRATE_EVERY, CALIBRATE_SECS,
};

/// 四级制冷、四个座、八对芯片、八束复用线：热 80+280=360，没超 400。
fn full() -> Rig {
    Rig {
        stages: 4,
        mounts: 4,
        pairs: 8,
        muxed: 8,
        helium: 4,
        cold: 1_000,
        powered: true,
        ..Rig::default()
    }
}

/// 五对芯片、十束普通线：热 50+300=350，五百个物理位。
fn plain() -> Rig {
    Rig {
        pairs: 5,
        lines: 10,
        muxed: 0,
        ..full()
    }
}

#[test]
fn lines_and_chips_both_limit_the_qubits() {
    assert_eq!(plain().state().unwrap().physical, 500);
    assert_eq!(full().state().unwrap().physical, 800);
    let few_lines = Rig { muxed: 3, ..full() };
    assert_eq!(few_lines.state().unwrap().physical, 300);
    let few_mounts = Rig {
        mounts: 1,
        ..full()
    };
    assert_eq!(few_mounts.state().unwrap().physical, 200);
}

#[test]
fn too_many_lines_warm_the_tower() {
    // 八对配十六束普通线：热 80+480=560，是能力的 1.4 倍，出错率 3000×1.96=5880。
    let hot = Rig {
        lines: 16,
        muxed: 0,
        ..full()
    };
    let s = hot.state().unwrap();
    assert_eq!((s.heat, s.cap, s.error), (560, 400, 5_880));
    assert_eq!(full().state().unwrap().error, 3_000);
    // 冷却水只有四成：能力 160，热 360 超过两倍。
    let dry = Rig {
        cold: 400,
        ..full()
    };
    assert_eq!(dry.state(), Err(Block::Warm));
    assert_eq!(Rig { cold: 0, ..full() }.state(), Err(Block::Cooling));
}

#[test]
fn each_task_has_its_own_best_distance() {
    let secs = |task, d| plan(&plain(), task, d).map(|p| p.secs);
    let best = |task| {
        let all = Distance::ALL.into_iter();
        all.filter_map(|d| Some((secs(task, d).ok()?, d)))
            .min()
            .unwrap()
            .1
    };
    assert_eq!(best(Task::Ratio), Distance::Three);
    assert_eq!(best(Task::Route), Distance::Five);
    assert_eq!(best(Task::Topic), Distance::Seven);
    // 一百五十步，距离 3 每步错 0.9%，算不完。
    assert_eq!(secs(Task::Schedule, Distance::Three), Err(Block::TooLong));
    // 距离 3：逻辑位 27 个，一段；20×0.009=0.18，重算 1/0.82 遍，120 秒变 147。
    let p = plan(&plain(), Task::Ratio, Distance::Three).unwrap();
    assert_eq!((p.logical, p.pieces, p.tries, p.secs), (27, 1, 1_220, 147));
}

#[test]
fn more_qubits_make_the_wide_task_one_piece() {
    let of = |rig: &Rig| plan(rig, Task::Schedule, Distance::Five).unwrap();
    assert_eq!((of(&plain()).logical, of(&plain()).pieces), (10, 2));
    assert_eq!((of(&full()).logical, of(&full()).pieces), (16, 1));
}

#[test]
fn a_motor_next_door_ruins_long_tasks_until_it_is_shielded() {
    let noisy = Rig { noisy: 2, ..full() };
    assert_eq!(noisy.state().unwrap().error, 6_000);
    let task = |rig: &Rig| plan(rig, Task::Schedule, Distance::Five);
    assert_eq!(task(&noisy), Err(Block::TooLong));
    let shielded = Rig {
        shields: 4,
        ..noisy
    };
    assert_eq!(task(&shielded), task(&full()));
}

#[test]
fn past_one_percent_a_larger_distance_only_makes_it_worse() {
    let of = |e| Distance::ALL.map(|d| d.logical_error(e));
    let [a, b, c] = of(3_000);
    assert!(a > b && b > c);
    let [a, b, c] = of(12_000);
    assert!(a < b && b < c);
}

fn special() -> Rig {
    Rig {
        machine: Machine::Special,
        stages: 2,
        mounts: 1,
        odds: 4,
        helium: 2,
        cold: 1_000,
        powered: true,
        ..Rig::default()
    }
}

#[test]
fn the_special_machine_is_slow_and_keeps_to_one_task() {
    let p = plan(&special(), Task::Ratio, Distance::Three).unwrap();
    assert_eq!(p.secs, 360);
    let half = Rig {
        odds: 2,
        ..special()
    };
    assert_eq!(plan(&half, Task::Ratio, Distance::Three).unwrap().secs, 720);
    assert_eq!(
        plan(&special(), Task::Topic, Distance::Three),
        Err(Block::Unsuited)
    );
    let mut r = Runner::default();
    assert!(r.set_task(Machine::Special, Task::Route));
    assert!(!r.set_task(Machine::Special, Task::Topic));
    r.made = 1;
    assert!(!r.set_task(Machine::Special, Task::Ratio));
    assert!(r.set_task(Machine::General, Task::Ratio));
}

/// 跑 `secs` 秒，返回每件事和发生在第几秒。
fn run(r: &mut Runner, rig: impl Fn(u64) -> Rig, secs: u64) -> Vec<(u64, Event)> {
    (1..=secs)
        .filter_map(|s| Some((s, r.second(&rig(s), 9)?)))
        .collect()
}

#[test]
fn it_calibrates_then_works_through_its_tapes() {
    let mut r = Runner::default();
    let log = run(&mut r, |_| plain(), 400);
    // 第一秒决定校准，三十秒后校准完，下一秒开题，再算 147 秒。
    let start = 1 + CALIBRATE_SECS;
    assert_eq!(log[0], (start, Event::Calibrated));
    assert_eq!(log[1], (start + 1, Event::Started(Task::Ratio)));
    assert_eq!(log[2], (start + 1 + 147, Event::Done(Task::Ratio)));
    assert_eq!(log[3].1, Event::Started(Task::Ratio));
    assert!(r.steady < CALIBRATE_EVERY);
}

#[test]
fn an_outage_only_delays_the_answer() {
    let done = |log: &[(u64, Event)]| {
        let mut all = log.iter().filter(|(_, e)| matches!(e, Event::Done(_)));
        all.next().unwrap().0
    };
    let steady = done(&run(&mut Runner::default(), |_| plain(), 400));
    let cut = |s| Rig {
        powered: !(60..100).contains(&s),
        ..plain()
    };
    assert_eq!(done(&run(&mut Runner::default(), cut, 400)), steady + 40);
}

#[test]
fn it_says_what_is_missing() {
    let r = Runner::default();
    let wait = |rig: Rig| r.wait(&rig, 1);
    assert_eq!(wait(full()), None);
    assert_eq!(r.wait(&full(), 0), Some(Block::Tape));
    assert_eq!(
        wait(Rig {
            stages: 3,
            ..full()
        }),
        Some(Block::Stages)
    );
    assert_eq!(
        wait(Rig {
            mounts: 0,
            ..full()
        }),
        Some(Block::Mount)
    );
    assert_eq!(
        wait(Rig {
            helium: 3,
            ..full()
        }),
        Some(Block::Helium)
    );
    assert_eq!(wait(Rig { pairs: 0, ..full() }), Some(Block::Chips));
    assert_eq!(wait(Rig { muxed: 0, ..full() }), Some(Block::Lines));
    let off = Rig {
        powered: false,
        ..full()
    };
    assert_eq!(wait(off), Some(Block::Power));
    assert!(r.wants_power(&off, 1) && !r.wants_power(&off, 0));
}
