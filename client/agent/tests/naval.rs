//! 出海遇敌的无头键鼠验收。只预置海面、码头和玩家船，敌舰必须在航行时出现。
use glam::{DQuat, DVec3, Vec3};
use mw_agent::{handle, OpenOptions, Session};
use mw_local_host::NewWorldSpec;
use mw_play::{i18n::tr, VoxelGame};
use mw_save::{ChunkStore, DirStore, Reader, StateStore};
use mw_scene::voxel::models::Models;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use serde_json::{json, Value};
use std::path::Path;

fn harbor(dir: &Path) -> std::sync::Arc<Registry> {
    let mut spec = NewWorldSpec::new(5);
    spec.preset = mw_worldgen::FLAT_PRESET.into();
    spec.creative = true;
    mw_local_host::create(dir, &spec).unwrap();
    let reg = VoxelGame::open_remote(
        &Models::default(),
        mw_net::RemoteChunkSource::pair().0,
        Vec3::ZERO,
        Default::default(),
        Default::default(),
    )
    .unwrap()
    .registry_arc();
    let mut store = DirStore::open(dir, &*reg).unwrap();
    let id = |name: &str| {
        reg.lookup(&format!("base:{name}"))
            .unwrap_or_else(|| panic!("缺少 {name}"))
    };
    let mut sea = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..8 {
                sea.set(
                    BlockPos::new(x, y, z).local(),
                    if y == 0 { id("stone") } else { id("water") },
                );
            }
        }
    }
    store.begin_batch();
    for x in -3..=3 {
        for z in -5..=2 {
            store.put(ChunkPos::new(x, 4, z), &sea);
        }
    }
    for x in 0..=2 {
        for z in 6..=10 {
            sea.set(BlockPos::new(x, 71, z).local(), id("stone"));
        }
    }
    let core = BlockPos::new(5, 73, 8);
    for x in -2..=2 {
        for z in -6..=5 {
            sea.set(core.offset([x, -1, z]).local(), id("planks"));
            if z == -5 || z == 5 {
                sea.set(core.offset([x, 0, z]).local(), id("planks"));
            }
        }
    }
    for (d, part) in [
        ([0, 0, 0], "vehicle_core:south"),
        ([0, 0, 3], "vehicle_engine"),
        ([0, -2, 4], "vehicle_propeller"),
        ([0, -1, -2], "gun_loader"),
        ([0, 0, -2], "gun_ring_light"),
        ([0, 1, -2], "planks"),
        ([0, 1, -3], "gun_barrel"),
        ([0, 1, -4], "gun_barrel"),
    ] {
        sea.set(core.offset(d).local(), id(part));
    }
    store.put(ChunkPos::new(0, 4, 0), &sea);
    store.update_meta(|m| m.spawn = Some([2, 72, 8])).unwrap();
    store.flush().unwrap();
    reg
}

fn issue(s: &mut Session, req: Value) {
    let result = handle(s, &req);
    assert_eq!(result["ok"], true, "{req}: {result}");
}
fn wait(s: &mut Session, seconds: f64) {
    issue(s, json!({"cmd":"agent.wait","seconds":seconds}));
}
fn click(s: &mut Session) {
    issue(s, json!({"cmd":"agent.act","use":true}));
}
fn seen(s: &Session, note: &str) -> bool {
    s.events.since(0).iter().any(|e| e.text.contains(note))
}
fn saved(dir: &Path, reg: &Registry, own: u32, foe: u32, won: bool) {
    let bytes = DirStore::open_readonly(dir, reg)
        .unwrap()
        .read_state("sea-voyage")
        .unwrap()
        .unwrap();
    let mut r = Reader::new(&bytes);
    assert_eq!(r.u8().unwrap(), 1);
    assert_eq!(r.u32().unwrap(), 1, "只登记一场遭遇");
    let _player = r.u64().unwrap();
    assert_eq!(r.u32().unwrap(), u32::from(won), "胜场");
    assert_eq!(r.u32().unwrap(), 0, "败场");
    let _resume = r.u64().unwrap();
    assert_eq!(r.u8().unwrap(), u8::from(!won));
    if !won {
        assert_eq!((r.u32().unwrap(), r.u32().unwrap()), (own, foe));
        let stock = r.u32().unwrap();
        assert!(stock <= 48);
    }
}
fn aim(s: &mut Session, own: u32, foe: u32, depth: f64) {
    let keys = s.game.vehicles();
    let pose = |id| {
        s.game
            .vehicle_pose(*keys.iter().find(|k| k.0 == id).unwrap())
            .unwrap()
    };
    let (us, them) = (pose(own), pose(foe));
    let pivot = DVec3::from(us.point_out([0.5, 1.5, -1.5]));
    let target = DVec3::from(them.at);
    let dt = ((target.distance(pivot) - 2.5) / 80.).max(0.);
    let lead = dt + 0.5;
    let bow = DVec3::from(them.way_out([0.5, 0., -7.5]));
    let at = target
        + DVec3::from(them.velocity) * lead
        + DQuat::from_scaled_axis(DVec3::from(them.spin) * lead) * bow;
    let point = DVec3::new(at.x, 72. - depth, at.z);
    let d = point - pivot - DVec3::from(us.surface_velocity(pivot.to_array())) * dt
        + DVec3::Y * (4.9 * dt * dt);
    issue(
        s,
        json!({"cmd":"agent.look","yaw":d.x.atan2(-d.z),"pitch":d.y.atan2(d.x.hypot(d.z))}),
    );
}

#[test]
fn sail_reload_and_sink() {
    let dir = std::env::temp_dir().join(format!("mw-naval-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let reg = harbor(&dir);
    let opts = OpenOptions {
        creative: true,
        dir: Some(dir.clone()),
        ..Default::default()
    };
    let mut s = Session::open(&opts).unwrap();
    s.game.set_vehicle_tilt(false);
    issue(
        &mut s,
        json!({"cmd":"agent.command","text":"/give shell_light_ap 12"}),
    );
    issue(
        &mut s,
        json!({"cmd":"agent.command","text":"/tp 5.5 75 -27.5"}),
    );
    wait(&mut s, 0.8);
    issue(
        &mut s,
        json!({"cmd":"agent.command","text":"/tp 2.5 72 8.5"}),
    );
    wait(&mut s, 1.);
    issue(&mut s, json!({"cmd":"agent.act","slot":8}));
    issue(&mut s, json!({"cmd":"agent.look","at":[5.5,73.5,8.5]}));
    click(&mut s);
    wait(&mut s, 1.);
    let key = s
        .game
        .driving()
        .unwrap_or_else(|| panic!("未离泊 {:?}", s.events.since(0)));
    assert_eq!(s.game.vehicles().len(), 1);
    let start = s.game.vehicle_pose(key).unwrap().at;
    issue(
        &mut s,
        json!({"cmd":"agent.act","forward":true,"seconds":1.2}),
    );
    wait(&mut s, 0.8);
    let ships = s.game.fleet_overview();
    eprintln!("离泊 {start:?}，遭遇 {ships:?} {:?}", s.events.since(0));
    assert!(s.game.vehicle_pose(key).unwrap().at[2] < start[2] - 0.1);
    assert_eq!(ships.len(), 2);
    let own = key.0;
    let foe = ships.iter().find(|v| v.id != own).unwrap().id;
    assert!(seen(&s, "发现敌舰"));
    wait(&mut s, 2.);
    eprintln!("交战存档前 {:?}", s.game.fleet_overview());
    issue(&mut s, json!({"cmd":"agent.quit"}));
    drop(s);
    saved(&dir, &reg, own, foe, false);
    let mut s = Session::open(&opts).unwrap();
    s.game.set_vehicle_tilt(false);
    wait(&mut s, 1.);
    eprintln!(
        "读回后 {:?} {:?}",
        s.game.fleet_overview(),
        s.events.since(0)
    );
    let restored = s.game.vehicles();
    assert_eq!(restored.len(), 2, "读档后没有额外船只");
    assert!(restored.contains(&key) && restored.iter().any(|k| k.0 == foe));
    wait(&mut s, 1.);
    for _ in 0..5 {
        let ring = s
            .game
            .vehicle_pose(key)
            .unwrap()
            .point_out([0.5, 0.28, -1.3]);
        issue(&mut s, json!({"cmd":"agent.look","at":ring}));
        click(&mut s);
        wait(&mut s, 0.5);
        if seen(&s, &tr("play.gun.enter")) {
            break;
        }
    }
    assert!(
        seen(&s, &tr("play.gun.enter")),
        "炮位 {:?} {:?}",
        s.game.player().body.eye(),
        s.events.since(0)
    );
    for depth in [0.55, 1., 0.2, 0.75, 1.25, 0., 0.9, 0.4] {
        click(&mut s);
        for _ in 0..10 {
            if seen(&s, "敌舰已击沉") {
                break;
            }
            aim(&mut s, own, foe, depth);
            wait(&mut s, 0.45);
        }
        if seen(&s, "敌舰已击沉") {
            break;
        }
        issue(&mut s, json!({"cmd":"agent.act","attack":true}));
        wait(&mut s, 1.5);
        eprintln!(
            "开炮后 {:?} {:?}",
            s.game.fleet_overview(),
            s.events.since(0).iter().rev().take(6).collect::<Vec<_>>()
        );
        if seen(&s, "敌舰已击沉") {
            break;
        }
    }
    assert!(seen(&s, &tr("play.gun.firing")) && seen(&s, &tr("play.gun.hit")));
    assert!(seen(&s, "敌舰已击沉"), "{:?}", s.events.since(0));
    issue(&mut s, json!({"cmd":"agent.quit"}));
    drop(s);
    saved(&dir, &reg, own, foe, true);
    std::fs::remove_dir_all(dir).unwrap();
}
