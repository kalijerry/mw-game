//! 通用工艺结构宿主（#6051）核心集成测试：
//! 伸缩 3 至 7 层、缺两块错一块报三项、拆一块暂停补回续做、区块卸载照常运转与在制存档往返。

mod process_site_kit;

use mw_factory_host::{FactoryState, WindowState};
use mw_machine::MachineView;
use mw_mod_structure::{PortKind, PROCESS_SAMPLE_CTRL};
use mw_runtime::MemoryStore;
use mw_world::BlockPos;
use process_site_kit::{Rig, CTRL};

#[test]
fn sample_telescopes_from_three_to_seven_layers() {
    let mut rig = Rig::new();
    for layers in 3..=7 {
        rig.build_sample(layers, true);
        let view = rig.state.process.view_at(CTRL).expect("process view");
        assert!(view.formed, "layers {layers} should form");
        assert_eq!(view.segments, layers);
        assert_eq!(view.slots, layers - 2);
        let fluid_in: Vec<u8> = view
            .ports
            .iter()
            .filter(|p| p.kind == PortKind::FluidIn)
            .map(|p| p.index)
            .collect();
        assert_eq!(fluid_in, vec![0, 1], "numbered fluid inputs #0 and #1");
        let ctrl_slots = rig
            .state
            .industry
            .read_machine(CTRL, |m| m.slots())
            .unwrap();
        assert_eq!(ctrl_slots, (layers - 2) as usize);
    }
}

#[test]
fn missing_two_and_wrong_one_reports_three_exact_coords() {
    let mut rig = Rig::new();
    rig.set(CTRL, PROCESS_SAMPLE_CTRL);
    rig.set(CTRL.offset([0, -1, 0]), "base:shell_t1");
    rig.set(CTRL.offset([0, 0, -1]), "base:port_item_in");
    rig.set(CTRL.offset([0, 0, 1]), "base:port_energy_t1");
    // 错放一格：[1,0,0] 放石头；缺两格：[2,0,0] 与 [3,0,0]。
    rig.set(CTRL.offset([1, 0, 0]), "base:stone");
    rig.set(CTRL.offset([4, 0, 0]), "base:port_item_out");
    rig.flush();

    let view = rig.state.process.view_at(CTRL).expect("tracked");
    assert!(!view.formed);
    assert_eq!(view.issues.len(), 3, "two missing + one wrong = 3");
    let mut got: Vec<BlockPos> = view.issues.iter().map(|i| i.pos).collect();
    got.sort();
    let mut want = vec![
        CTRL.offset([1, 0, 0]),
        CTRL.offset([2, 0, 0]),
        CTRL.offset([3, 0, 0]),
    ];
    want.sort();
    assert_eq!(got, want);
    assert!(rig.state.process.is_unformed_empty(CTRL));
}

#[test]
fn breaking_one_block_pauses_and_rebuilding_resumes_with_batches_kept() {
    let mut rig = Rig::new();
    rig.build_sample(3, true);
    rig.pick_gear();
    let ingot = rig.item_id("iron_ingot");
    let gear = rig.item_id("gear");
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    rig.state
        .industry
        .with_machine(CTRL.offset([0, 0, -1]), |m| m.input.insert(ingot, 2))
        .unwrap();
    rig.state
        .industry
        .with_machine(CTRL.offset([-1, 1, 0]), |m| {
            m.tanks_in[0].write().unwrap().fill(water, 500).unwrap();
        })
        .unwrap();
    rig.state.advance(500).unwrap();
    let before = rig
        .state
        .industry
        .read_machine(CTRL, |m| {
            let b = m.batches();
            (b.len(), b[0].progress_ms)
        })
        .unwrap();
    assert_eq!(before.0, 1, "batch should be in flight");

    // 拆掉一块外壳 -> 暂停，保留在制批次、进度与缓冲。
    rig.set(CTRL.offset([2, 0, 0]), "base:air");
    rig.flush();
    assert!(!rig.state.process.view_at(CTRL).unwrap().formed);
    let win = rig.state.machine_window(CTRL, 1).expect("broken window");
    assert_eq!(win.process.as_ref().unwrap().stall, 1);
    assert_eq!(win.process.as_ref().unwrap().issues.len(), 1);
    assert_ne!(win.feed, mw_factory_host::PowerFeed::Cable);
    rig.state.advance(3_000).unwrap();
    let paused = rig
        .state
        .industry
        .read_machine(CTRL, |m| {
            let b = m.batches();
            (b.len(), b[0].progress_ms)
        })
        .unwrap();
    assert_eq!(paused, before, "paused structure must not advance batches");

    // 补回 -> 接着做并交付到出料口。
    rig.set(CTRL.offset([2, 0, 0]), "base:shell_t1");
    rig.flush();
    rig.state.advance(2_000).unwrap();
    let out = rig
        .state
        .industry
        .read_machine(CTRL.offset([4, 0, 0]), |m| m.output.count(gear))
        .unwrap();
    assert_eq!(out, 1);
    let win_after = rig.state.machine_window(CTRL, 2).unwrap();
    assert_eq!(win_after.state, WindowState::Idle);
    assert!(win_after.process.as_ref().unwrap().formed);
    assert!(win_after
        .process
        .as_ref()
        .unwrap()
        .ports
        .iter()
        .any(|p| p.kind == 1 && p.contents.iter().any(|(k, n, _)| k == "gear" && *n == 1)));
    let ctrl_t1 = rig
        .state
        .industry
        .read_machine(CTRL, |m| m.tanks_in[1].read().unwrap().amount())
        .unwrap();
    assert_eq!(ctrl_t1, 500);
}

#[test]
fn chunk_unload_keeps_running_and_save_reload_restores_inflight_batch_and_buffers() {
    let mut rig = Rig::new();
    rig.build_sample(5, true);
    rig.pick_gear();
    let ingot = rig.item_id("iron_ingot");
    let gear = rig.item_id("gear");
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    rig.state
        .industry
        .with_machine(CTRL.offset([0, 0, -1]), |m| m.input.insert(ingot, 2))
        .unwrap();
    rig.state
        .industry
        .with_machine(CTRL.offset([-1, 1, 0]), |m| {
            m.tanks_in[0].write().unwrap().fill(water, 750).unwrap();
        })
        .unwrap();
    rig.state.advance(400).unwrap();

    // 在制期间存档，验证重开后结构、在制批次、进度与流体缓冲都在。
    let before = rig
        .state
        .industry
        .read_machine(CTRL, |m| {
            let b = m.batches();
            (
                b.len(),
                b[0].progress_ms,
                m.tanks_in[1].read().unwrap().amount(),
            )
        })
        .unwrap();
    assert_eq!(before.0, 1);
    assert_eq!(before.2, 750);
    let mut store = MemoryStore::default();
    assert!(rig.state.save_domains(&mut store).is_empty());
    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let (mut restored, _) =
        FactoryState::open_restored(&rig.reg, items, &recipes, 7, &mut store).unwrap();
    restored
        .align(rig.state.industry.now_ms(), &mut store)
        .unwrap();
    let load_events: Vec<_> = rig
        .world
        .loaded()
        .map(mw_world::WorldEvent::ChunkLoaded)
        .collect();
    let mut chests2 = mw_mod_logistics::site::Containers::new(&rig.reg, 64);
    restored.on_events(&rig.world, &load_events, &mut chests2);
    let v = restored.process.view_at(CTRL).expect("restored view");
    assert!(v.formed);
    assert_eq!(v.segments, 5);
    assert_eq!(v.slots, 3);
    let after_load = restored
        .industry
        .read_machine(CTRL, |m| {
            let b = m.batches();
            (
                b.len(),
                b[0].progress_ms,
                m.tanks_in[1].read().unwrap().amount(),
            )
        })
        .unwrap();
    assert_eq!(
        after_load, before,
        "save/reload keeps in-flight batch & fluid buffer"
    );

    // 卸载控制器所在区块：原实例仍保持成形并照常推进至产出。
    rig.world.remove_chunk(CTRL.chunk());
    rig.flush();
    assert!(rig.state.process.view_at(CTRL).unwrap().formed);
    rig.state.advance(2_000).unwrap();
    let out = rig
        .state
        .industry
        .read_machine(CTRL.offset([6, 0, 0]), |m| m.output.count(gear))
        .unwrap();
    assert_eq!(out, 1);
}
