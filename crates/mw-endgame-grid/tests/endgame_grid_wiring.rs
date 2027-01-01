//! 终局设备电网接线跨模块集成测试。

use mw_coord::Coord;
use mw_endgame::catalyst::Forge;
use mw_endgame::resolver::{Resolver, Rings, SampleKind, Yield};
use mw_endgame::vault_tower::{Eta, LayerError, MAX_LAYERS};
use mw_endgame_grid::collector::POWER_PER_UNIT;
use mw_endgame_grid::site::{kind, Cell};
use mw_endgame_grid::{CatalystUnit, CollectorUnit, ResolverUnit, Site, TowerSite};
use mw_power::{ChargeMode, Grid, GridSpec, LoadReq, Port, Power, PowerClient, Source, SourceKind};

fn port(seq: u32) -> Port {
    Port {
        node: 0,
        tier: 7,
        width: 4,
        seq,
    }
}

fn make_grid(source_out: Power) -> Grid {
    let mut g = Grid::new(GridSpec {
        nodes: 1,
        ..GridSpec::default()
    });
    let src = g.add_source(Source {
        port: port(1),
        kind: SourceKind::Free,
        priority: 1,
        max_output: 100_000,
    });
    g.set_free_output(src, source_out);
    g
}

fn make_resolver(seq: u32) -> ResolverUnit {
    let yields = vec![Yield { item: 1, full: 600 }, Yield { item: 3, full: 15 }];
    let sample = SampleKind {
        item: 100,
        level: 1,
        yields,
    };
    let core = Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, sample);
    let mut u = ResolverUnit::new(port(seq), core, 1_000_000);
    u.add_working_fluid(1_000_000);
    u.add_samples(4);
    u
}

fn make_catalyst(seq: u32, converge: bool, ml: u64) -> CatalystUnit {
    let mut f = Forge::new(2, 1, ml, 10_000_000);
    f.converge_array = converge;
    let mut u = CatalystUnit::new(port(seq), f, 100);
    u.order(2);
    u
}

fn grant_all(u: &dyn PowerClient, t: u64) -> Vec<Power> {
    u.requests(t).iter().map(|r| r.demand).collect()
}

fn step_with(u: &mut dyn PowerClient, until: u64, step: u64) {
    let mut now = 0u64;
    let g = grant_all(u, now);
    u.step(now, &g);
    while now < until {
        let cap = u
            .next_event_ms(now)
            .map_or(now + step, |e| e.min(now + step));
        let next = cap.min(until);
        if next <= now {
            break;
        }
        now = next;
        let g = grant_all(u, now);
        u.step(now, &g);
    }
}

fn assert_bad_restore<F: FnMut(&[u8]) -> Result<(), String>>(snap: &[u8], mut try_fn: F) {
    assert!(try_fn(&snap[..snap.len() - 1]).is_err());
    let mut extra = snap.to_vec();
    extra.push(0xAA);
    assert!(try_fn(&extra).is_err());
}

#[test]
fn site_far_coord_roundtrip_and_isolation() {
    let mut grid = make_grid(0);
    let mut site = Site::new();
    let a: Cell = [1_i64 << 40, Coord::MIN + 10, Coord::MAX - 10];
    let b: Cell = [2_i64 << 40, Coord::MIN + 10, Coord::MAX - 10];
    let c: Cell = [-(1_i64 << 48), 0, 1_i64 << 48];
    let t: Cell = [Coord::MAX - 1, -(1_i64 << 42), 7];

    let _ca = site.place_resolver(a, make_resolver(10)).unwrap();
    let _cb = site
        .place_collector(b, CollectorUnit::new(port(11), 3))
        .unwrap();
    let _cc = site
        .place_catalyst(c, make_catalyst(12, true, 50_000))
        .unwrap();
    let tw = TowerSite::build(&mut grid, port(13), 2, 4_321, ChargeMode::Any, 2);
    assert!(site.place_tower(t, tw));
    assert!(site.record_client(a, 101) && site.record_client(b, 102));
    assert!(site.record_client(c, 103) && !site.record_client(t, 104));
    assert!(site.resolver(a).is_some() && site.collector(a).is_none());
    assert!(site.collector(b).is_some() && site.catalyst(c).is_some());

    let saved = site.save();
    let mut other = Site::new();
    let _ra = other.place_resolver(a, make_resolver(10)).unwrap();
    let _rb = other
        .place_collector(b, CollectorUnit::new(port(11), 1))
        .unwrap();
    let _rc = other.place_catalyst(c, make_catalyst(12, true, 0)).unwrap();
    let rtw = TowerSite::build(&mut grid, port(13), 2, 0, ChargeMode::Any, 2);
    assert!(other.place_tower(t, rtw));
    for (cell, k, bytes) in &saved {
        other.restore(*cell, *k, bytes).unwrap();
    }
    assert_eq!(other.save(), saved);

    let mut ids = Vec::new();
    assert_eq!(site.remove_with(a, &mut grid, |id| ids.push(id)), Some(0));
    assert_eq!(
        site.remove_with(t, &mut grid, |id| ids.push(id)),
        Some(4_321_000)
    );
    assert_eq!(
        (ids, site.client_id(a), site.client_id(b)),
        (vec![101], None, Some(102))
    );
    assert_eq!(site.len(), 2);
}

#[test]
fn multi_device_grid_conservation_and_tower_buffer() {
    let source_out: Power = 1_000;
    let init_units = 200_000u64;
    let mut grid = make_grid(source_out);
    let tower = TowerSite::build(&mut grid, port(9), 2, init_units, ChargeMode::Any, 2);
    let mut site = Site::new();
    let (cr, cc, cl) = ([0, 0, 0], [1, 0, 0], [2, 0, 0]);
    let mut clients: Vec<Box<dyn PowerClient>> = vec![
        site.place_resolver(cr, make_resolver(20)).unwrap(),
        site.place_catalyst(cc, make_catalyst(21, false, 100_000))
            .unwrap(),
        site.place_collector(cl, CollectorUnit::new(port(22), 2))
            .unwrap(),
    ];

    let (total_dt, step_dt) = (20_000u64, 5_000u64);
    let (mut now, mut col_spent, mut saw_empty) = (0u64, 0u64, false);
    while now < total_dt {
        let mut reqs: Vec<LoadReq> = Vec::new();
        let mut ranges = Vec::new();
        for (i, c) in clients.iter().enumerate() {
            let mut list = c.requests(now);
            list.iter_mut().for_each(|r| r.id = i);
            let start = reqs.len();
            reqs.extend(list);
            ranges.push(start..reqs.len());
        }
        let alloc = grid.dispatch(&reqs);
        saw_empty |= matches!(tower.eta(&grid, &alloc), Eta::EmptyIn(_));
        for (i, c) in clients.iter_mut().enumerate() {
            let g: Vec<Power> = alloc.loads[ranges[i].clone()]
                .iter()
                .map(|l| l.granted)
                .collect();
            if i == 2 {
                col_spent += g.iter().sum::<Power>() * step_dt;
            }
            c.step(now, &g);
        }
        grid.advance(&alloc, step_dt);
        now += step_dt;
    }
    clients.iter_mut().for_each(|c| c.step(now, &[]));

    assert!(saw_empty, "源输出小于总负荷时储能塔应放空倒计时");
    let res_spent = site
        .resolver(cr)
        .unwrap()
        .unit
        .read()
        .unwrap()
        .spent_milli();
    let cat_h = site.catalyst(cc).unwrap();
    let cat = cat_h.unit.read().unwrap();
    let supply = init_units * 1_000 + source_out * total_dt;
    let demand = grid.stored(tower.store()) + res_spent + cat.spent_milli() + col_spent;
    assert_eq!(supply, demand, "电网与三台终局设备之间能量必须守恒");
    assert_eq!(
        (cat.forge().done, col_spent),
        (2, POWER_PER_UNIT * 2 * total_dt)
    );
}

#[test]
fn coarse_and_fine_steps_match_across_units() {
    let until = 40_000u64;
    let (mut col_f, mut col_c) = (
        CollectorUnit::new(port(30), 2),
        CollectorUnit::new(port(30), 2),
    );
    step_with(&mut col_f, until, 1_000);
    step_with(&mut col_c, until, 10_000);
    assert_eq!(col_f.snapshot(), col_c.snapshot());

    let (mut cat_f, mut cat_c) = (
        make_catalyst(31, true, 50_000),
        make_catalyst(31, true, 50_000),
    );
    step_with(&mut cat_f, until, 1_000);
    step_with(&mut cat_c, until, 10_000);
    assert_eq!(cat_f.snapshot(), cat_c.snapshot());

    let (mut res_f, mut res_c) = (make_resolver(32), make_resolver(32));
    step_with(&mut res_f, until, 1_000);
    step_with(&mut res_c, until, 10_000);
    assert_eq!(res_f.snapshot(), res_c.snapshot());
}

#[test]
fn corrupted_snapshots_are_rejected_without_mutating_state() {
    let mut col = CollectorUnit::new(port(40), 3);
    col.step(0, &[POWER_PER_UNIT * 3]);
    col.step(12_000, &[POWER_PER_UNIT * 3]);
    let col_s = col.snapshot();
    assert_bad_restore(&col_s, |b| col.restore(b));
    assert_eq!(col.snapshot(), col_s);

    let mut cat = make_catalyst(41, false, 10_000);
    let cat_s = cat.snapshot();
    assert_bad_restore(&cat_s, |b| cat.restore(b));
    let mut bad_mode = cat_s.clone();
    bad_mode[0..4].copy_from_slice(&500u32.to_le_bytes());
    let mut bad_node = cat_s.clone();
    bad_node[76..80].copy_from_slice(&300u32.to_le_bytes());
    assert!(cat.restore(&bad_mode).is_err() && cat.restore(&bad_node).is_err());
    assert_eq!(cat.snapshot(), cat_s);

    let mut res = make_resolver(42);
    let res_s = res.snapshot();
    assert_bad_restore(&res_s, |b| res.restore(b));
    let mut bad_ring = res_s.clone();
    bad_ring[37] = 255;
    assert!(res.restore(&bad_ring).is_err() && res.snapshot() == res_s);

    let mut site = Site::new();
    let _c = site
        .place_collector([5, 6, 7], CollectorUnit::new(port(43), 1))
        .unwrap();
    assert!(site.restore([5, 6, 7], kind::RESOLVER, &res_s).is_err());
    assert!(site.restore([5, 6, 7], kind::TOWER, &[1]).is_err());
}

#[test]
fn catalyst_scale_port_change_and_tower_max_layers() {
    let mut cat = make_catalyst(50, true, 20_000);
    cat.set_regen_units(2);
    cat.set_scale(4, 200);
    assert_eq!((cat.slots(300), cat.slots(10_000)), (1, 4));
    cat.add_catalyst(5_000);
    cat.take_residue(1_000);
    cat.set_array(false);
    assert_eq!(cat.focus_permille(), 0);

    let mut col = CollectorUnit::new(port(51), 1);
    col.set_port(port(99));
    assert_eq!(col.requests(0)[0].port, port(99));

    let mut grid = make_grid(0);
    let mut tower = TowerSite::build(&mut grid, port(52), MAX_LAYERS - 1, 10, ChargeMode::Any, 1);
    assert!(tower.add_layer(&mut grid).is_ok());
    assert_eq!(tower.layers(), MAX_LAYERS);
    assert_eq!(tower.add_layer(&mut grid), Err(LayerError::AtMax));
}
