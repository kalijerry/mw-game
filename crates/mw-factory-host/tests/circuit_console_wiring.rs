//! 回路接线、控制台告警与控制室面板的集成验证。

mod circuit_rig;

use circuit_rig::*;
use mw_circuit::{Cell, Piece, PortInput, LINK_MS};
use mw_mod_factory::CoverWant;
use mw_world::{BlockPos, Chunk, ChunkPos, Coord, AIR};

const DESK: BlockPos = BlockPos::new(8, 4, 8);
const DESK_WIRE: Cell = [8, 5, 8];
const PANEL: BlockPos = BlockPos::new(13, 4, 1);

/// 确保 `pos` 所在区块已载入世界。
fn ensure_chunk(r: &mut Rig, pos: BlockPos) {
    let cp = ChunkPos::new(
        pos.x.div_euclid(16),
        pos.y.div_euclid(16),
        pos.z.div_euclid(16),
    );
    if r.world.chunk(cp).is_none() {
        r.world.insert_chunk(cp, Chunk::filled(AIR));
        r.world.drain_events();
    }
}

/// 在指定世界位置放置方块，自动补齐区块。
fn place_at(r: &mut Rig, pos: BlockPos, name: &str) {
    ensure_chunk(r, pos);
    r.place(pos, name);
}

/// 将指定位置拆成空气。
fn clear_at(r: &mut Rig, pos: BlockPos) {
    r.world.set_block(pos, AIR);
    r.feed();
}

/// 按 50ms 步进并驱动主机周期性刷新（包含控制台告警检查）。
fn step_with_edits(r: &mut Rig, ms: u64) {
    for _ in 0..ms / 50 {
        r.step(50);
        let edits = r.factory.take_block_edits(&r.world);
        assert!(edits.is_empty());
    }
}

/// 读取机器是否处于运行放行状态。
fn machine_running(r: &Rig, pos: BlockPos) -> bool {
    r.factory
        .industry
        .read_machine(pos, |m| m.regulation().0 > 0)
        .unwrap()
}

#[test]
fn circuit_clock_offset_has_links_stale_and_unhear() {
    let mut r = Rig::open();
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    assert!(!r.factory.has_circuit_links());

    // 世界钟领先工厂 5 秒时，重新对接后仍能按工厂时刻作废未来读数。
    r.factory.join_circuit(&mut r.circuit, 5_000);
    assert_eq!(r.factory.stale_after(&r.circuit), None);

    // 工厂钟推进到领先世界钟的状态，再喂入一条未来时刻的读数。
    r.factory.advance(2_000).unwrap();
    r.factory.align_circuit(1_000);
    let far_future = 1_000 + LINK_MS + 500;
    r.factory.feed_circuit(&[PortInput {
        at_ms: far_future,
        cell: [CRUSHER.x, CRUSHER.y, CRUSHER.z],
        face: TOP,
        level: Some(15),
    }]);

    let stale = r.factory.stale_after(&r.circuit);
    assert!(stale.is_some(), "晚于电路最远时刻的读数应被标为过期");

    // 作废过期读数后，不再残留待生效消息，机器保持原状。
    r.factory.unhear_circuit(stale.unwrap());
    assert_eq!(r.factory.stale_after(&r.circuit), None);
    for _ in 0..20 {
        r.run_factory(50);
    }
    assert!(r.stopped(), "过期读数作废后开关件不应被错误放行");

    // 更改面件会标记待取变化，取走后恢复为空。
    r.cover(CRUSHER, TOP, None);
    // Rig::cover 内部已取走变化；再贴回并通过 industry 直接修改验证 has_circuit_links。
    let spec = mw_mod_factory::cover_item(TOP, Some(&CoverWant::Switch(1)));
    r.factory.industry.configure(CRUSHER, &spec).unwrap();
    assert!(r.factory.has_circuit_links());
    let _ = r.factory.take_circuit_links();
    assert!(!r.factory.has_circuit_links());
}

#[test]
fn console_alarm_triggers_full_clears_and_removes_port() {
    let mut r = Rig::open();
    place_at(&mut r, DESK, "base:control_console");
    r.part(DESK_WIRE, Piece::Wire(0));

    // 初始有电正常运转，告警信号为 0。
    step_with_edits(&mut r, 2_000);
    assert_eq!(r.circuit.level(DESK_WIRE), 0);

    // 断电后等待检查周期及电路传递，信号升至满强度 15。
    clear_at(&mut r, CABLE);
    step_with_edits(&mut r, 3_000);
    assert_eq!(r.circuit.level(DESK_WIRE), 15);

    // 恢复电缆供电并等待超过检查周期，告警清零。
    place_at(&mut r, CABLE, "base:cable");
    step_with_edits(&mut r, 3_000);
    assert_eq!(r.circuit.level(DESK_WIRE), 0);

    // 拆除控制台后，对应信号端口从电路中撤掉。
    clear_at(&mut r, DESK);
    step_with_edits(&mut r, 200);
    let desk_cell: Cell = [DESK.x, DESK.y, DESK.z];
    assert!(
        !r.circuit.port_cells().contains(&desk_cell),
        "拆除控制台后不应保留端口"
    );
    assert_eq!(r.circuit.level(DESK_WIRE), 0);
}

#[test]
fn control_room_rejections_range_dedup_and_removal() {
    let mut r = Rig::open();
    // 非面板位置与未知按键均被拒绝。
    assert_eq!(r.factory.industry.control_room_view(PANEL), None);
    assert!(r.factory.press_site(PANEL, "control_room_stop").is_err());

    place_at(&mut r, PANEL, "base:control_room_panel");
    assert!(r.factory.press_site(PANEL, "unknown_key").is_err());
    assert!(r.factory.press_site(PANEL, "control_room_start").is_err());

    // 恰好在 RANGE=32 边界上的调节器纳入管理，33 格外的忽略。
    let edge_dial = PANEL.offset([32, 0, 0]);
    let edge_machine = edge_dial.offset([0, 0, 1]);
    let far_dial = PANEL.offset([-33, 0, 0]);
    let far_machine = far_dial.offset([0, 0, 1]);
    // 同一台边界机器再贴一个更近的调节器，面板视图应去重只保留一项。
    let closer_dial = PANEL.offset([31, 0, 0]);

    place_at(&mut r, edge_machine, "base:electrolyzer_t4");
    place_at(&mut r, edge_dial, "base:process_regulator");
    place_at(&mut r, closer_dial, "base:process_regulator");
    place_at(&mut r, far_machine, "base:electrolyzer_t4");
    place_at(&mut r, far_dial, "base:process_regulator");
    r.run(50, 100);

    let view = r.factory.industry.control_room_view(PANEL).unwrap();
    assert!(!view.stopped);
    assert_eq!(view.loops.len(), 1, "超距回路不纳入且同机多调节器应去重");

    // 停车只停范围内机器，超距机器保持运行。
    r.factory.press_site(PANEL, "control_room_stop").unwrap();
    r.run(50, 200);
    assert!(!machine_running(&r, edge_machine));
    assert!(machine_running(&r, far_machine));

    // 拆除面板后视图为空，之前被面板按住的机器恢复放行。
    clear_at(&mut r, PANEL);
    r.run(50, 100);
    assert_eq!(r.factory.industry.control_room_view(PANEL), None);
    assert!(machine_running(&r, edge_machine));
}

fn control_room_trace(step: u64) -> Vec<(bool, (bool, bool, bool))> {
    let mut r = Rig::open();
    let m1 = BlockPos::new(10, 4, 4);
    let m2 = BlockPos::new(10, 4, 8);
    let m3 = BlockPos::new(10, 4, 12);
    for m in [m1, m2, m3] {
        place_at(&mut r, m, "base:electrolyzer_t4");
        place_at(&mut r, m.offset([3, 0, 0]), "base:process_regulator");
    }
    place_at(&mut r, PANEL, "base:control_room_panel");
    r.run(step, 100);

    let snap = |r: &Rig| {
        let view = r.factory.industry.control_room_view(PANEL).unwrap();
        (
            view.stopped,
            (
                machine_running(r, m1),
                machine_running(r, m2),
                machine_running(r, m3),
            ),
        )
    };

    let mut out = vec![snap(&r)];
    r.factory.press_site(PANEL, "control_room_stop").unwrap();
    for _ in 0..10 {
        r.run(step, 500);
        out.push(snap(&r));
    }
    r.factory.press_site(PANEL, "control_room_start").unwrap();
    for _ in 0..10 {
        r.run(step, 500);
        out.push(snap(&r));
    }
    out
}

#[test]
fn control_room_sequence_is_step_deterministic() {
    let want = control_room_trace(50);
    // 确认过程中确实经历了远近分步启停。
    assert!(want.iter().any(|&(s, r)| s && r == (true, true, false)));
    assert!(want.iter().any(|&(s, r)| !s && r == (true, false, false)));
    for step in [100, 500] {
        assert_eq!(control_room_trace(step), want, "步长 {step} 应一致");
    }
}

#[test]
fn far_coord_console_and_control_room_wiring() {
    const FAR_X: Coord = 1_000_000_000_000;
    const FAR_Z: Coord = -1_000_000_000_000;
    let origin = BlockPos::new(FAR_X, 4, FAR_Z);

    let mut r = Rig::open();
    let gen = origin;
    let cable = origin.offset([1, 0, 0]);
    let crusher = origin.offset([2, 0, 0]);
    let desk = origin.offset([5, 0, 0]);
    let wire: Cell = [desk.x, desk.y + 1, desk.z];

    place_at(&mut r, gen, "base:generator");
    place_at(&mut r, cable, "base:cable");
    place_at(&mut r, crusher, "base:crusher");
    place_at(&mut r, desk, "base:control_console");
    assert_eq!(r.factory.industry.add_fuel(gen, "coal", 64), 64);
    r.insert(crusher, 64);
    r.part(wire, Piece::Wire(0));

    // 远坐标控制台告警触发与清除。
    step_with_edits(&mut r, 2_000);
    assert_eq!(r.circuit.level(wire), 0);
    clear_at(&mut r, cable);
    step_with_edits(&mut r, 3_000);
    assert_eq!(r.circuit.level(wire), 15);
    place_at(&mut r, cable, "base:cable");
    step_with_edits(&mut r, 3_000);
    assert_eq!(r.circuit.level(wire), 0);

    // 远坐标控制室面板测距、按顺序启停与 64 位坐标保持。
    let panel = origin.offset([10, 0, 0]);
    let near_m = panel.offset([0, 0, 3]);
    let near_d = panel.offset([3, 0, 3]);
    let far_m = panel.offset([0, 0, 10]);
    let far_d = panel.offset([3, 0, 10]);
    place_at(&mut r, near_m, "base:electrolyzer_t4");
    place_at(&mut r, near_d, "base:process_regulator");
    place_at(&mut r, far_m, "base:electrolyzer_t4");
    place_at(&mut r, far_d, "base:process_regulator");
    place_at(&mut r, panel, "base:control_room_panel");
    r.run(50, 100);

    assert!(machine_running(&r, near_m));
    assert!(machine_running(&r, far_m));
    r.factory.press_site(panel, "control_room_stop").unwrap();
    r.run(50, 200);
    assert!(machine_running(&r, near_m), "远坐标下近机应晚停");
    assert!(!machine_running(&r, far_m), "远坐标下远机应先停");
    r.run(50, 2_000);
    assert!(!machine_running(&r, near_m));
    assert!(!machine_running(&r, far_m));

    r.factory.press_site(panel, "control_room_start").unwrap();
    r.run(50, 200);
    assert!(machine_running(&r, near_m), "远坐标下近机应先开");
    assert!(!machine_running(&r, far_m), "远坐标下远机应晚开");
}
