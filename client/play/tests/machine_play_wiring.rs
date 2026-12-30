//! 客户端玩法层整机、朝向、窗口打开、配方与面模式接线集成测试：
//! 覆盖整机占位与四朝向一致、缺料诊断与窗口状态文本、非法朝向与槽位拒收、
//! 步长无关确定性，以及超越 `i32` 范围的 64 位 `Coord` 远坐标确定性。
#![cfg(feature = "factory")]

use mw_factory_host::FactoryState;
use mw_machine::machine_bodies::hulls;
use mw_machine::{face_toward, FaceMode, ItemIo, FACE_STEPS};
use mw_mod_logistics::site::Containers;
use mw_play::window_text::status_text;
use mw_play::{default_blocks, default_items, WindowState};
use mw_world::{
    body, BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR,
};
use std::sync::Arc;

const FAR_X: Coord = 5_000_000_003;
const FAR_Y: Coord = 4;
const FAR_Z: Coord = -5_000_000_005;

fn far_pos(dx: i32, dy: i32, dz: i32) -> BlockPos {
    BlockPos::new(FAR_X, FAR_Y, FAR_Z).offset([dx, dy, dz])
}

struct Scene {
    reg: Arc<Registry>,
    world: World,
    state: FactoryState,
    containers: Containers,
}

impl Scene {
    fn new() -> Self {
        let reg = Arc::new(default_blocks().unwrap());
        let (items, recipes) = default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let containers = Containers::new(&*reg, 64);
        let mut world = World::new();
        let origin = far_pos(0, 0, 0);
        for cx in -1..=1 {
            for cz in -1..=1 {
                world.insert_chunk(
                    origin.offset([cx * 16, 0, cz * 16]).chunk(),
                    Chunk::filled(AIR),
                );
            }
        }
        world.drain_events();
        Self {
            reg,
            world,
            state,
            containers,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) -> Vec<(BlockPos, BlockId)> {
        let id = if name == "air" {
            AIR
        } else {
            self.reg.lookup(&format!("base:{name}")).unwrap()
        };
        self.world.set_block_with(pos, id, &*self.reg);
        let mut events = self.world.drain_events();
        let fallen = body::mend(&mut self.world, &*self.reg, &events);
        events.extend(self.world.drain_events());
        self.state
            .on_events(&self.world, &events, &mut self.containers);
        fallen
    }
}

#[test]
fn whole_machine_facings_and_fill_cells_wire_at_far_coord() {
    let mut s = Scene::new();
    let home = far_pos(0, 0, 0);
    let flat: Vec<_> = hulls()
        .iter()
        .map(|h| format!("base:{}", h.block))
        .filter(|name| {
            s.reg.lookup(name).is_some()
                && ["east", "south", "west"]
                    .iter()
                    .any(|f| s.reg.lookup(&format!("{name}:{f}")).is_none())
        })
        .collect();
    assert!(flat.is_empty(), "整机缺四朝向：{flat:?}");

    let press_id = s.reg.lookup("base:press_t3").unwrap();
    let east_id = s.reg.lookup("base:press_t3:east").unwrap();
    assert!(s.reg.is_usable(press_id) && s.reg.is_usable(east_id));

    let stone_pos = far_pos(-6, 0, -6);
    assert!(s.put(stone_pos, "stone").is_empty());
    assert!(body::home_of(&s.world, &*s.reg, stone_pos).is_none());
    assert!(body::home_of(&s.world, &*s.reg, far_pos(64, 0, 64)).is_none());

    assert!(s.put(home, "press_t3").is_empty());
    let north_cells: Vec<_> = body::cells_of(&*s.reg, home, press_id).collect();
    assert!(!north_cells.is_empty());
    for &cell in &north_cells {
        assert_eq!(
            body::home_of(&s.world, &*s.reg, cell),
            Some((home, press_id))
        );
    }
    assert!(s.state.industry.is_machine(home));

    // 转向朝东后旧占位应替换为新朝向的占位并仍指向同一主格。
    assert!(s.put(home, "press_t3:east").is_empty());
    let east_cells: Vec<_> = body::cells_of(&*s.reg, home, east_id).collect();
    assert!(!east_cells.is_empty());
    for &cell in &east_cells {
        assert_eq!(
            body::home_of(&s.world, &*s.reg, cell),
            Some((home, east_id))
        );
    }
    for old_cell in north_cells.iter().filter(|c| !east_cells.contains(c)) {
        assert_eq!(s.world.block(*old_cell), Some(AIR));
    }

    // 拆掉任意占位格应使整机倒下并从工业侧注销。
    assert_eq!(s.put(east_cells[0], "air"), vec![(home, east_id)]);
    assert_eq!(s.world.block(home), Some(AIR));
    assert!(!s.state.industry.is_machine(home));
}

#[test]
fn machine_window_open_recipe_wiring_and_missing_material_diagnosis() {
    let mut s = Scene::new();
    let (press_pos, crusher_pos, stone_pos) =
        (far_pos(0, 0, 0), far_pos(2, 0, 0), far_pos(4, 0, 0));
    let unloaded_pos = far_pos(-64, 0, -64);
    s.put(press_pos, "press");
    s.put(crusher_pos, "crusher");
    s.put(stone_pos, "stone");

    assert!(s.state.machine_window(stone_pos, 1).is_none());
    assert!(s.state.machine_window(unloaded_pos, 1).is_none());

    let win = s.state.machine_window(press_pos, 7).unwrap();
    assert_eq!((win.rev, win.choice), (7, None));
    assert!(!win.recipes.is_empty());

    let press_recipe = s.state.industry.machine_recipe_options(press_pos)[0];
    let crusher_recipe = s.state.industry.machine_recipe_options(crusher_pos)[0];
    assert_ne!(press_recipe, crusher_recipe);

    // 拒收非法目标、不存在的配方与跨机种配方。
    let ind = &mut s.state.industry;
    assert!(ind
        .set_machine_recipe(stone_pos, Some(press_recipe))
        .is_err());
    assert!(ind.set_machine_recipe(unloaded_pos, None).is_err());
    assert!(ind.set_machine_recipe(press_pos, Some(u32::MAX)).is_err());
    assert!(ind
        .set_machine_recipe(press_pos, Some(crusher_recipe))
        .is_err());
    assert_eq!(s.state.machine_window(press_pos, 8).unwrap().choice, None);

    // 锁定合法配方后窗口同步显示缺料诊断与非空状态文本。
    s.state
        .industry
        .set_machine_recipe(press_pos, Some(press_recipe))
        .unwrap();
    let locked = s.state.machine_window(press_pos, 9).unwrap();
    assert_eq!((locked.rev, locked.choice), (9, Some(press_recipe)));
    assert_eq!((locked.state, locked.reason), (WindowState::Idle, 3));
    assert!(!locked.missing.is_empty());
    let text = status_text(&locked, &|k| {
        s.state
            .industry
            .items()
            .id(k)
            .map_or_else(|| k.to_owned(), |id| id.0.to_string())
    });
    assert!(!text.is_empty());

    s.state
        .industry
        .set_machine_recipe(press_pos, None)
        .unwrap();
    assert_eq!(s.state.machine_window(press_pos, 10).unwrap().choice, None);
}

#[test]
fn machine_face_modes_reject_invalid_faces_and_sync_window_mask() {
    let mut s = Scene::new();
    let pos = far_pos(0, 0, 0);
    s.put(pos, "press");

    for (face, step) in FACE_STEPS.iter().enumerate() {
        assert_eq!(face_toward(pos, pos.offset(*step)), Some(face));
    }
    assert_eq!(face_toward(pos, pos), None);
    assert_eq!(face_toward(pos, pos.offset([1, 1, 0])), None);
    assert_eq!(face_toward(pos, pos.offset([2, 0, 0])), None);

    let (before, after) = s
        .state
        .industry
        .with_machine(pos, |m| {
            m.set_face_mode(0, FaceMode::In);
            m.set_face_mode(3, FaceMode::Out);
            m.set_face_mode(5, FaceMode::Closed);
            let before = m.faces();
            m.set_face_mode(FACE_STEPS.len(), FaceMode::Closed);
            m.set_face_mode(usize::MAX, FaceMode::In);
            assert_eq!(m.face_mode(0), FaceMode::In);
            assert_eq!(m.face_mode(1), FaceMode::Both);
            assert_eq!(m.face_mode(3), FaceMode::Out);
            assert_eq!(m.face_mode(5), FaceMode::Closed);
            (before, m.faces())
        })
        .unwrap();
    assert_eq!(before, after);
    assert_eq!(s.state.machine_window(pos, 1).unwrap().faces, before);

    let clamped = s
        .state
        .industry
        .with_machine(pos, |m| {
            m.set_faces(u16::MAX);
            m.faces()
        })
        .unwrap();
    assert_eq!(clamped, 0x0fff);
    assert_eq!(s.state.machine_window(pos, 2).unwrap().faces, 0x0fff);
}

#[test]
fn machine_slot_rejection_and_step_size_determinism_at_far_coord() {
    let (mut a, mut b) = (Scene::new(), Scene::new());
    let (kiln_pos, stone_pos) = (far_pos(0, 0, 0), far_pos(2, 0, 0));
    a.put(kiln_pos, "earth_kiln");
    a.put(stone_pos, "stone");
    b.put(kiln_pos, "earth_kiln");

    assert!(a.state.industry.with_machine(stone_pos, |_| ()).is_none());
    assert!(a
        .state
        .industry
        .with_machine(far_pos(64, 0, -64), |_| ())
        .is_none());

    let log = a.state.industry.items().id("log").unwrap().0;
    let dirt = a.state.industry.items().id("dirt").unwrap().0;
    let charcoal = a.state.industry.items().id("charcoal").unwrap().0;

    // 零数量插入不得增加库存。
    let zero = a
        .state
        .industry
        .with_machine(kiln_pos, |m| {
            ItemIo::insert(m, log, 0);
            m.input.count(log)
        })
        .unwrap();
    assert_eq!(zero, 0);

    for ind in [&mut a.state.industry, &mut b.state.industry] {
        ind.with_machine(kiln_pos, |m| {
            ItemIo::insert(m, log, 4);
            ItemIo::insert(m, dirt, 1);
        })
        .unwrap();
    }
    for _ in 0..300 {
        a.state.advance(100).unwrap();
    }
    for _ in 0..60 {
        b.state.advance(500).unwrap();
    }

    let win_a = a.state.machine_window(kiln_pos, 1).unwrap();
    let win_b = b.state.machine_window(kiln_pos, 1).unwrap();
    assert_eq!(win_a, win_b);
    assert!(win_a.inputs.is_empty());
    let out = |s: &Scene| {
        s.state
            .industry
            .read_machine(kiln_pos, |m| m.output.count(charcoal))
    };
    assert_eq!((out(&a), out(&b)), (Some(5), Some(5)));
}
