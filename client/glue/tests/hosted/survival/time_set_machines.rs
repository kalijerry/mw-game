//! 改时刻不动熔炉和机器的进度（决策 0005 G3，原单机用例，#3351）。
use super::life_environment::say;
use crate::{creative, world};
use mw_net_glue::{Stepper, Window};
use mw_play::{Furnace, MachineWindow};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

const FURNACE: [i32; 3] = [-2, 0, -2];
/// 机器窗口命令：放料、加燃料。
const INSERT: u8 = 0;
const FUEL: u8 = 1;

fn op(region: Region, kind: u8, slot: usize, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count,
    }
}

fn take(b: &mut Stepper, item: &str, n: u32) -> usize {
    b.hold(item, n).unwrap();
    let id = b.items.id(item).unwrap();
    (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
        .unwrap_or_else(|| panic!("背包里没有 {item}"))
}

/// 装 64 份铜矿和 4 块煤。
fn load_furnace(b: &mut Stepper, at: BlockPos) {
    let window = Window::Furnace([at.x, at.y, at.z]);
    let from = take(b, "copper_ore", 64);
    b.slots(window, &[op(Region::Player, KIND_QUICK, from, 64)])
        .unwrap();
    let from = take(b, "coal", 4);
    let ops = [
        op(Region::Player, KIND_CLICK, from, 4),
        op(Region::Machine, KIND_CLICK, 2, 4),
    ];
    b.slots(window, &ops).unwrap();
}

fn furnace(b: &mut Stepper, at: BlockPos) -> Furnace {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应是熔炉");
    b.game.install_remote_furnace(at, &data).unwrap();
    let shared = b.game.furnace_at(at).expect("那里应是熔炉");
    let f = shared.read().unwrap().clone();
    f
}

fn machine(b: &mut Stepper, at: BlockPos) -> MachineWindow {
    let data = b.machine(at).unwrap().expect("那里应是机器");
    let (_, inner) = mw_play::LockWindow::window(&data).unwrap();
    let mut window = MachineWindow::decode(inner).unwrap();
    window.rev = 0;
    window
}

fn order(b: &mut Stepper, at: BlockPos, kind: u8, item: &str, n: u32) {
    b.hold(item, n).unwrap();
    let key = b.net.factory([at.x, at.y, at.z], kind, item, n);
    let key = key.expect("命令没有发出");
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())), "{item}");
}

const SIM_STEP_MS: u64 = 50;

/// 等客户端环境镜像的模拟时钟追到服务端当前时刻。
fn wait_sim(b: &mut Stepper, expected_ms: u64) {
    b.until("时钟", |b| {
        b.game.environment_view().sim_ms == expected_ms
    })
    .unwrap();
}

/// 走到模拟时钟的 291 秒，这时装炉，到 305 秒刚好烧了 14 秒。
fn walk_to_291s(b: &mut Stepper, now_ms: u64) {
    wait_sim(b, now_ms);
    b.beats(((291_000u64.saturating_sub(now_ms)) / SIM_STEP_MS) as usize)
        .unwrap();
    wait_sim(b, 291_000);
}

/// 熔炉 14 秒：4 锭完成、第 5 锭 2000/3000 毫秒、燃料余 18000 毫秒。
fn assert_at_305s(f: &Furnace) {
    assert_eq!((f.progress_ms, f.fuel_left_ms), (2_000, 18_000));
    assert_eq!(f.output.map(|s| s.count), Some(4));
}

fn change_time(b: &mut Stepper, lines: &[&str], expected_sim: u64) {
    wait_sim(b, expected_sim);
    let mut last_phase = b.game.environment_view().phase_ms;
    for &line in lines {
        say(b, line);
        // 明确设昼夜时顺便等到新快照送达客户端，确认模拟时钟未动且没有漏掉回包。
        match line {
            "/time set day" => {
                b.until("白天快照", |b| {
                    let v = b.game.environment_view();
                    v.phase_ms == mw_play::TimeOfDay::Day.phase_ms(v.day_length_ms)
                        && v.sim_ms == expected_sim
                })
                .unwrap();
                last_phase = b.game.environment_view().phase_ms;
            }
            "/time set midnight" => {
                b.until("午夜快照", |b| {
                    let v = b.game.environment_view();
                    v.phase_ms == mw_play::TimeOfDay::Midnight.phase_ms(v.day_length_ms)
                        && v.sim_ms == expected_sim
                })
                .unwrap();
                last_phase = b.game.environment_view().phase_ms;
            }
            _ => {}
        }
    }
    if !matches!(
        lines.last().copied(),
        Some("/time set day" | "/time set midnight")
    ) {
        b.until("时刻快照", |b| {
            let v = b.game.environment_view();
            v.phase_ms != last_phase && v.sim_ms == expected_sim
        })
        .unwrap();
    }
    assert_eq!(b.game.environment_view().sim_ms, expected_sim);
}

#[test]
fn time_set_at_305s_keeps_the_furnace_identical() {
    let mut w = world(7);
    let b = &mut w.bench;
    creative(b);
    b.set(FURNACE, "base:furnace").unwrap();
    let at = b.at(FURNACE[0], FURNACE[1], FURNACE[2]);
    walk_to_291s(b, 0);
    load_furnace(b, at);
    b.beats(280).unwrap();
    wait_sim(b, 305_000);
    let before = furnace(b, at);
    assert_at_305s(&before);
    change_time(
        b,
        &[
            "/time set day",
            "/time set midnight",
            "/time set 6",
            "/time add 12",
        ],
        305_000,
    );
    assert_eq!(furnace(b, at), before);
}

#[test]
fn time_set_at_305s_leaves_the_factory_and_furnace_alone() {
    let mut w = world(7);
    let b = &mut w.bench;
    creative(b);
    let [fire, dynamo, cable, mill] = [-2, 0, 1, 2].map(|x| [x, 0, -2]);
    for (rel, name) in [
        (fire, "base:furnace"),
        (dynamo, "base:generator"),
        (cable, "base:cable"),
        (mill, "base:crusher"),
    ] {
        b.set(rel, name).unwrap();
    }
    b.beats(2).unwrap();
    let pos = |b: &Stepper, r: [i32; 3]| b.at(r[0], r[1], r[2]);
    let (fire, dynamo, mill) = (pos(b, fire), pos(b, dynamo), pos(b, mill));
    order(b, dynamo, FUEL, "coal", 32);
    order(b, mill, INSERT, "copper_ore", 64);
    walk_to_291s(b, 100);
    load_furnace(b, fire);
    b.beats(280).unwrap();
    wait_sim(b, 305_000);

    let furnace_before = furnace(b, fire);
    assert_at_305s(&furnace_before);
    let machines = [machine(b, mill), machine(b, dynamo)];
    assert!(!machines[0].inputs.is_empty() && !machines[0].outputs.is_empty());
    change_time(
        b,
        &["/time set day", "/time set midnight", "/time set day"],
        305_000,
    );
    assert_eq!(furnace(b, fire), furnace_before);
    assert_eq!([machine(b, mill), machine(b, dynamo)], machines);
}
