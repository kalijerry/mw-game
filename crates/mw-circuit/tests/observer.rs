//! 六向侦测器与发射器/投掷器受控端测试：单步满强度脉冲、对向脉冲时钟与 v4 存档恢复。

use mw_circuit::{Cell, Piece, Site, DOMAIN, RECEIVERS, STEP_MS};
use mw_signal::{facing6_to_face, offset_cell, opposite_face};

fn front_and_back(origin: Cell, front: u8) -> (Cell, Cell) {
    let f = facing6_to_face(front).unwrap();
    let b = opposite_face(f).unwrap();
    (
        offset_cell(origin, f).unwrap(),
        offset_cell(origin, b).unwrap(),
    )
}

#[test]
fn observer_emits_single_step_full_pulse_only_out_back_in_all_six_directions() {
    for front in 0..6u8 {
        let obs: Cell = [1_000_000_000, 64, -2_000_000_000];
        let (front_cell, back_cell) = front_and_back(obs, front);
        let mut site = Site::new();
        site.advance(0, &[]);
        site.edit(obs, Some(Piece::Observer { on: false, front }));
        site.edit(back_cell, Some(Piece::Wire(0)));
        // 侦测正面放置与初始状态同步不误触发。
        site.init_observer_front(obs, 10);
        assert_eq!(site.advance(STEP_MS, &[]).writes, vec![]);
        assert_eq!(site.level(back_cell), 0);
        assert_eq!(site.level(front_cell), 0);

        // 模拟作物成长/树叶变化/熔炉状态变化。
        assert!(site.watches_cell(front_cell));
        site.notify_block(front_cell, 11);
        site.advance(STEP_MS * 2, &[]);
        assert_eq!(site.level(back_cell), 15, "front={front} 应从背面输出 15");
        assert_eq!(site.level(front_cell), 0, "front={front} 正面不应输出");

        // 仅维持 1 步。
        site.advance(STEP_MS * 3, &[]);
        assert_eq!(site.level(back_cell), 0, "front={front} 脉冲应仅维持 1 步");
    }
}

#[test]
fn facing_observers_form_deterministic_pulse_clock() {
    let a: Cell = [0, 10, 0];
    let b: Cell = [1, 10, 0];
    let wire_a: Cell = [-1, 10, 0];
    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit(
        a,
        Some(Piece::Observer {
            on: false,
            front: 1,
        }),
    ); // east -> b
    site.init_observer_front(a, 0);
    site.edit(wire_a, Some(Piece::Wire(0)));
    site.edit(
        b,
        Some(Piece::Observer {
            on: false,
            front: 3,
        }),
    ); // west -> a
    site.init_observer_front(b, 50);
    // 放置 b 相当于 a 的正面由空气变为侦测器方块 51。
    site.notify_block(b, 51);

    let mut samples = Vec::new();
    for step in 1..=8u64 {
        site.advance(step * STEP_MS, &[]);
        samples.push(site.level(wire_a));
    }
    assert_eq!(samples, vec![15, 0, 15, 0, 15, 0, 15, 0]);
}

#[test]
fn save_v4_persists_observer_state_and_emitter_cursor_across_reload() {
    let obs: Cell = [5, 20, -3];
    let disp_idx = RECEIVERS
        .iter()
        .position(|&n| n == "base:dispenser:east")
        .unwrap() as u8;
    let drop_idx = RECEIVERS
        .iter()
        .position(|&n| n == "base:dropper:up")
        .unwrap() as u8;
    let disp: Cell = [6, 20, -3];
    let drop: Cell = [7, 20, -3];
    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit(
        obs,
        Some(Piece::Observer {
            on: false,
            front: 4,
        }),
    ); // up
    site.init_observer_front(obs, 3);
    site.edit(disp, Some(Piece::Receiver(disp_idx)));
    site.edit(drop, Some(Piece::Receiver(drop_idx)));
    site.set_emitter_next_slot(disp, 4);
    site.set_emitter_next_slot(drop, 7);
    site.notify_block([5, 21, -3], 9);

    let bytes = site.save().expect("含侦测器与游标的电路应生成存档");
    assert_eq!(DOMAIN, "signal-circuit");
    let mut loaded = Site::load(&bytes).expect("v4 存档应成功读回");
    assert_eq!(loaded.emitter_next_slot(disp), 4);
    assert_eq!(loaded.emitter_next_slot(drop), 7);
    assert_eq!(loaded.observer_front(obs), Some([5, 21, -3]));
    assert!(loaded.watches_cell([5, 21, -3]));
    // 未处理的 pending 方块变化应在恢复后的下一步照常输出脉冲。
    loaded.edit([5, 19, -3], Some(Piece::Wire(0)));
    loaded.advance(STEP_MS, &[]);
    assert_eq!(loaded.level([5, 19, -3]), 15);
    loaded.advance(STEP_MS * 2, &[]);
    assert_eq!(loaded.level([5, 19, -3]), 0);
}

#[test]
fn receivers_list_all_six_dispenser_and_dropper_facings_and_emit_rises() {
    for prefix in ["base:dispenser", "base:dropper"] {
        for suffix in ["", ":east", ":south", ":west", ":up", ":down"] {
            let full = format!("{prefix}{suffix}");
            assert!(RECEIVERS.contains(&full.as_str()), "缺少受控端 {full}");
        }
    }
    let idx = RECEIVERS
        .iter()
        .position(|&n| n == "base:dropper:up")
        .unwrap() as u8;
    let lever: Cell = [0, 5, 0];
    let drop: Cell = [1, 5, 0];
    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit(drop, Some(Piece::Receiver(idx)));
    site.edit(lever, Some(Piece::Switch(mw_circuit::Switch::Lever, false)));
    site.advance(STEP_MS, &[]);
    assert!(site.rises().is_empty());

    site.edit(lever, Some(Piece::Switch(mw_circuit::Switch::Lever, true)));
    site.advance(STEP_MS * 2, &[]);
    assert_eq!(site.rises(), vec![(STEP_MS * 2, drop)]);
}

#[test]
fn observer_states_allocate_distinct_face_and_pulse_texture_slots() {
    use mw_world::BlockRegistry;
    let mut reg = mw_world::Registry::new();
    mw_circuit::register_observer_blocks(&mut reg).unwrap();
    let off = reg.def(reg.lookup("base:observer").unwrap()).unwrap();
    let on = reg.def(reg.lookup("base:observer_on").unwrap()).unwrap();
    // 面 5（north/-Z 侦测面）必须独立于 side（east=0），且常态/脉冲外观各自独立。
    assert_ne!(off.textures[5], off.textures[0]);
    assert_ne!(on.textures[5], on.textures[0]);
    assert_ne!(off.textures[4], off.textures[5]);
    assert_ne!(off.textures[4], on.textures[4]);
    assert_ne!(off.textures[5], on.textures[5]);
}

#[test]
fn relocate_emitters_preserves_cursors_across_chains_and_swaps() {
    let (a, b, c): (Cell, Cell, Cell) = ([10, 5, 0], [11, 5, 0], [12, 5, 0]);
    let mut site = Site::new();
    site.set_emitter_next_slot(a, 3);
    site.set_emitter_next_slot(b, 7);
    // 链式搬移 a -> b, b -> c；两阶段提起后写入，不丢失任何游标。
    site.relocate_emitters(&[(a, b), (b, c)]);
    assert_eq!(site.emitter_next_slot(a), 0);
    assert_eq!(site.emitter_next_slot(b), 3);
    assert_eq!(site.emitter_next_slot(c), 7);
    // 互换 b <-> c。
    site.relocate_emitters(&[(b, c), (c, b)]);
    assert_eq!(site.emitter_next_slot(b), 7);
    assert_eq!(site.emitter_next_slot(c), 3);
}
