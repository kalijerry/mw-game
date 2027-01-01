//! 废城探险模组接线集成测试：清单与三站点模块注册、世界存档往返与 64 位远坐标、
//! 登记台复明闭环、物资柜生命周期与边界、泵站满罐/配电/滤材取消与推进粒度确定性。

use mw_expedition::map::{passage, LAMP_OFF, LAMP_ON};
use mw_expedition::report::{BatchEventKind, StopReason};
use mw_expedition::rules::{DRAINAGE, DRY_ML, FLOODED_ML, LIGHTING, LOCKER as LOOT};
use mw_expedition::service::FILTER_ITEM;
use mw_mod_expedition::{
    Depot, DepotModule, DepotSnapshot, Locker, LockerModule, LockerSnapshot, Pump, PumpModule,
    PumpSnapshot, PumpState, DEPOT_ID, LOCKER_ID, MANIFEST, PUMP_ID,
};
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};
use mw_runtime::sites::Site;
use mw_runtime::{BlockPos, Coord, MemoryStore, Module, ModuleSet, RawCmd, World, WorldConfig};

fn modules() -> ModuleSet {
    let mut set = ModuleSet::new();
    set.add(DepotModule);
    set.add(PumpModule);
    set.add(LockerModule);
    set
}

fn submit(w: &mut World, target: &str, player: u64, op: u64, cmd: &str) -> Vec<u8> {
    let rev = w.revision(target).unwrap();
    let payload = cmd.as_bytes().to_vec();
    let raw = RawCmd {
        target: target.into(),
        player,
        op,
        expected_revision: rev,
        payload,
    };
    w.submit(raw).unwrap().output
}

fn at(op: &str, p: BlockPos, tail: &str) -> String {
    format!("{op} {} {} {}{tail}", p.x, p.y, p.z)
}

fn reply_read(reqs: &[WorldRequest], vals: impl IntoIterator<Item = String>) -> Vec<String> {
    let Some(WorldRequest::Read { id, .. }) = reqs.first() else {
        panic!("expected a world read request");
    };
    std::iter::once(id.to_string()).chain(vals).collect()
}

fn reply_pump_read(p: &mut Pump, powered: bool, passage_cells: &[&str]) {
    let lamp = if powered { LAMP_ON } else { LAMP_OFF }.to_owned();
    let vals = std::iter::once(lamp).chain(passage_cells.iter().map(|c| (*c).to_owned()));
    let args = reply_read(&p.view().world_requests(), vals);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    p.edit("world", &refs).unwrap();
}

fn pos(x: i64, y: i64, z: i64) -> BlockPos {
    BlockPos::new(Coord::from(x), Coord::from(y), Coord::from(z))
}

#[test]
fn manifest_and_three_modules_register_and_roundtrip_world_store() {
    assert_eq!(MANIFEST.id, "expedition");
    assert_eq!(MANIFEST.namespaces, &["expedition"]);
    assert_eq!(MANIFEST.domains, &[DEPOT_ID, LOCKER_ID, PUMP_ID]);
    assert_eq!(DepotModule.id(), DEPOT_ID);
    assert_eq!(LockerModule.id(), LOCKER_ID);
    assert_eq!(PumpModule.id(), PUMP_ID);

    let far = 1_000_000_000_077i64;
    let (p_depot, p_pump, p_locker) = (pos(far, 12, -5), pos(-far, 6, 9), pos(0, 4, far));
    let cfg = WorldConfig {
        seed: 42,
        ..Default::default()
    };
    let mut w = modules().build(cfg).unwrap();
    submit(&mut w, DEPOT_ID, 1, 1, &at("place", p_depot, ""));
    submit(&mut w, PUMP_ID, 1, 2, &at("place", p_pump, ""));
    submit(&mut w, LOCKER_ID, 1, 3, &at("place", p_locker, ""));
    submit(&mut w, DEPOT_ID, 7, 1, &at("store", p_depot, " gear 2"));
    let unload_tail = format!(" {} 1", LOOT[0].0);
    submit(
        &mut w,
        LOCKER_ID,
        7,
        2,
        &at("unload", p_locker, &unload_tail),
    );

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut restored = modules().build(cfg).unwrap();
    restored.load(&mut store).unwrap();

    let dv = &restored.snapshot::<DepotSnapshot>().unwrap().1[&p_depot];
    assert_eq!(dv.accepts("gear"), 1);
    assert_eq!(dv.contributions.get(&7), Some(&2));

    let pv = &restored.snapshot::<PumpSnapshot>().unwrap().1[&p_pump];
    assert_eq!(pv.state, PumpState::Broken);
    assert_eq!(pv.stop_reason, StopReason::MissingParts);

    let lv = &restored.snapshot::<LockerSnapshot>().unwrap().1[&p_locker];
    let left = lv.stock().into_iter().find(|(k, _)| k == LOOT[0].0);
    let expected = (LOOT[0].1 > 1).then(|| u64::from(LOOT[0].1 - 1));
    assert_eq!(left.map(|(_, v)| v), expected);
}

#[test]
fn depot_lighting_world_link_and_validation() {
    let mut d = Depot::place(&[]).unwrap();
    assert!(d.view().stock().is_empty());
    assert_eq!(d.delay_ms(0), None);
    assert!(!d.advance(0, 1_000, 0));
    assert!(d.edit("unknown", &[]).is_err());

    for (item, n) in LIGHTING {
        assert_eq!(d.view().accepts(item), u64::from(n));
        d.edit_by(Some(3), "store", &[item, &n.to_string()])
            .unwrap();
        assert_eq!(d.view().accepts(item), 0);
    }
    assert!(d.delay_ms(0).is_some());
    assert!(d.advance(0, 1_000, 0));

    let reqs = d.view().world_requests();
    let Some(WorldRequest::Read { offsets, .. }) = reqs.first() else {
        panic!("expected depot lamp read request");
    };
    let lamp_count = offsets.len();
    let args = reply_read(&reqs, std::iter::repeat_n(LAMP_OFF.to_owned(), lamp_count));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    d.edit("world", &refs).unwrap();

    let writes: Vec<u32> = d
        .view()
        .world_requests()
        .into_iter()
        .filter_map(|r| match r {
            WorldRequest::Write { id, .. } => Some(id),
            WorldRequest::Read { .. } => None,
        })
        .collect();
    assert_eq!(writes.len(), lamp_count);
    for wid in writes {
        d.edit("done", &[&wid.to_string(), "1"]).unwrap();
    }

    assert!(d.advance(1_000, 2_000, 0));
    let reqs2 = d.view().world_requests();
    let args2 = reply_read(&reqs2, std::iter::repeat_n(LAMP_ON.to_owned(), lamp_count));
    let refs2: Vec<&str> = args2.iter().map(String::as_str).collect();
    d.edit("world", &refs2).unwrap();

    let restored = Depot::decode(&d.encode()).unwrap();
    assert!(restored.view().lit);
    assert_eq!(restored.delay_ms(2_000), None);
    let delivered = restored
        .view()
        .report
        .events()
        .iter()
        .filter(|e| e.kind == BatchEventKind::Delivered)
        .count();
    assert_eq!(delivered, LIGHTING.len());
    assert!(Depot::decode(&[0u8; 2]).is_err());
}

#[test]
fn locker_lifecycle_validation_and_persistence() {
    let mut locker = Locker::place(&[]).unwrap();
    assert_eq!(locker.delay_ms(0), None);
    assert!(!locker.advance(0, 5_000, 0));
    assert!(locker.edit("store", &["gear", "1"]).is_err());
    assert!(locker.edit("unload", &["no_such_item", "1"]).is_err());

    let (first_item, first_qty) = LOOT[0];
    let over_qty = (first_qty + 1).to_string();
    assert!(locker.edit("unload", &[first_item, &over_qty]).is_err());
    locker
        .edit("unload", &[first_item, &first_qty.to_string()])
        .unwrap();

    let restored = Locker::decode(&locker.encode()).unwrap();
    assert!(restored.view().left.iter().all(|(k, _)| *k != first_item));
    assert!(restored.view().stock().iter().all(|(k, _)| k != first_item));
    assert!(Locker::decode(&[0u8; 3]).is_err());

    let over: Vec<u8> = LOOT
        .iter()
        .flat_map(|(_, m)| (m + 1).to_le_bytes())
        .collect();
    assert!(Locker::decode(&over).is_err());
}

#[test]
fn pump_tank_full_cap_filter_cancel_and_validation() {
    let mut p = Pump::place(&[]).unwrap();
    assert!(p.edit("priority", &["invalid"]).is_err());
    assert!(p.edit("unknown_op", &[]).is_err());

    for (item, n) in DRAINAGE {
        assert_eq!(p.view().accepts(item), u64::from(n));
        p.edit("store", &[item, &n.to_string()]).unwrap();
        assert_eq!(p.view().accepts(item), 0);
    }

    p.advance(0, 1_000, 0);
    let blocked: Vec<&str> = passage().iter().map(|c| c.1).collect();
    reply_pump_read(&mut p, true, &blocked);

    p.edit("output_free", &["0"]).unwrap();
    assert_eq!(p.view().stop_reason, StopReason::TankFull);
    let before_l = p.view().water_l;
    p.advance(1_000, 11_000, 0);
    assert_eq!(p.view().water_l, before_l);

    p.edit("output_free", &["inf"]).unwrap();
    p.edit("cap", &["10"]).unwrap();
    p.edit("lift", &["on"]).unwrap();
    p.edit("filter_add", &["2"]).unwrap();
    assert_eq!(p.view().stock(), vec![(FILTER_ITEM.to_owned(), 2u64)]);
    p.edit("filter_reserve", &["1"]).unwrap();

    let opened = p.edit("filter_request", &["1"]).unwrap();
    assert_eq!(opened.len(), 12);
    let oid = u64::from_le_bytes(opened[0..8].try_into().unwrap());
    let out = p.edit("filter_cancel", &[&oid.to_string()]).unwrap();
    assert!(u32::from_le_bytes(out.try_into().unwrap()) > 0);
    p.edit("lighting_confirm", &[]).unwrap();

    let restored = Pump::decode(&p.encode()).unwrap();
    assert!(restored.view().lighting_confirmed);
    assert_eq!(restored.view().stock_summary.on_hand, 2);

    let mut bad_water = vec![0u8, 0u8];
    bad_water.extend((FLOODED_ML + 1).to_le_bytes());
    assert!(Pump::decode(&bad_water).is_err());
}

#[test]
fn pump_advance_step_granularity_is_deterministic() {
    let run = |step_ms: u64| {
        let mut p = Pump::place(&[]).unwrap();
        for (item, n) in DRAINAGE {
            p.edit("store", &[item, &n.to_string()]).unwrap();
        }
        p.advance(0, 1_000, 7);
        let blocked: Vec<&str> = passage().iter().map(|c| c.1).collect();
        reply_pump_read(&mut p, true, &blocked);

        let mut now = 1_000u64;
        while now < 11_000 {
            let next = (now + step_ms).min(11_000);
            p.advance(now, next, 7);
            now = next;
        }
        (p.view().water_l, p.view().pump_energy, p.encode())
    };

    let (coarse, sec, fine) = (run(10_000), run(1_000), run(500));
    assert!(coarse.0 > DRY_ML / 1_000);
    assert_eq!(coarse, sec);
    assert_eq!(sec, fine);
}
