//! 多边沿漫舷进水、船体破口灌水质量增长、自由液面稳性衰减与离水自排水测试。
mod common;
use common::{at, fill, place, run, world, Land};
use mw_motion::{Pose, Quat};
use mw_vehicle::{rooms, Cell, Grid};

fn roll_pose(x: f64, y: f64, z: f64, angle_rad: f64) -> Pose {
    let half = angle_rad * 0.5;
    Pose {
        at: [x, y, z],
        turn: Quat([0.0, 0.0, half.sin(), half.cos()]),
        ..Pose::REST
    }
}

fn open_barge(w_half: i32, h: i32, l_half: i32, mat: Cell) -> Grid {
    let mut g = Grid::new();
    fill(&mut g, [-w_half, 0, -l_half], [w_half, h, l_half], mat);
    for x in (-w_half + 1)..w_half {
        for y in 1..=h {
            for z in (-l_half + 1)..l_half {
                g.remove([x, y, z]);
            }
        }
    }
    g
}

fn steel_plate() -> Cell {
    Cell::block(7.8 * 0.20, 120.0).with_physics(0.20, 1.05, true)
}

#[test]
fn heeling_either_gunwale_underwater_triggers_overtopping_flood() {
    let (land, mut w) = (Land::sea(), world());
    let hull = open_barge(4, 3, 6, steel_plate());
    // 分别向左舷（+Z 正转）和右舷（+Z 负转）倾覆 40° 置于浅吃水处，确保仅单侧舷缘没入水中。
    let port = w
        .add(
            hull.clone(),
            &roll_pose(-25.0, -3.2, 0.0, 40.0_f64.to_radians()),
        )
        .unwrap();
    let stbd = w
        .add(hull, &roll_pose(25.0, -3.2, 0.0, -40.0_f64.to_radians()))
        .unwrap();
    run(&mut w, &land, 40);
    let hp = w.hydro_status(port).unwrap();
    let hs = w.hydro_status(stbd).unwrap();
    assert!(
        hp.flood_mass > 1.0 && hp.flood_fraction > 0.01,
        "port gunwale dip must flood: {hp:?}"
    );
    assert!(
        hs.flood_mass > 1.0 && hs.flood_fraction > 0.01,
        "starboard gunwale dip must flood (fixes single-fixed-lip bug): {hs:?}"
    );
}

#[test]
fn hull_breach_fills_water_mass_reduces_air_volume_and_sinks_vessel() {
    let (land, mut w) = (Land::sea(), world());
    let hull = open_barge(4, 5, 6, steel_plate());
    let id = w.add(hull, &at(0.0, -3.7, 0.0)).unwrap();
    run(&mut w, &land, 120);
    let before_s = w.status(id).unwrap();
    let before_h = w.hydro_status(id).unwrap();
    let before_y = place(&w, id)[1];
    assert_eq!(before_h.flood_mass, 0.0);

    // 破坏水线以下底壳 2×2 格，触发真实破口进水直至沉没。
    for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        w.edit(id, [x, 0, z], None).unwrap();
    }
    let mut prev_flood = 0.0f32;
    let mut prev_mass = w.status(id).unwrap().mass;
    for _ in 0..10 {
        run(&mut w, &land, 60);
        let h = w.hydro_status(id).unwrap();
        let s = w.status(id).unwrap();
        assert!(
            h.flood_mass >= prev_flood - 1e-3,
            "flood mass must grow monotonically: {prev_flood} -> {}",
            h.flood_mass
        );
        assert!(
            s.mass >= prev_mass - 1e-3,
            "total ship mass must grow with floodwater: {prev_mass} -> {}",
            s.mass
        );
        prev_flood = h.flood_mass;
        prev_mass = s.mass;
        // 船体完全灌满并沉至水下后停止循环，避免撞击海底碎格影响进水单调性断言。
        if h.flood_fraction > 0.99 && place(&w, id)[1] < -10.0 {
            break;
        }
    }
    let after_h = w.hydro_status(id).unwrap();
    assert!(
        after_h.flood_mass > 100.0,
        "breach must admit substantial water: {after_h:?}"
    );
    assert!(
        after_h.cavity_air_submerged < before_h.cavity_air_submerged,
        "air cavity must shrink as water enters: before={}, after={}",
        before_h.cavity_air_submerged,
        after_h.cavity_air_submerged
    );
    assert!(
        after_h.freeboard < before_h.freeboard,
        "freeboard must drop: before={}, after={}",
        before_h.freeboard,
        after_h.freeboard
    );
    assert!(
        place(&w, id)[1] < before_y - 1.5,
        "breached vessel must sink significantly: before_y={before_y}, after_y={}",
        place(&w, id)[1]
    );
    assert!(w.status(id).unwrap().mass > before_s.mass + 100.0);
}

#[test]
fn patching_breach_stops_inflow_and_lifting_clear_drains_water() {
    let (land, mut w) = (Land::sea(), world());
    let hull = open_barge(4, 5, 6, steel_plate());
    let id = w.add(hull, &at(0.0, -3.7, 0.0)).unwrap();
    run(&mut w, &land, 60);
    w.edit(id, [0, 0, 0], None).unwrap();
    run(&mut w, &land, 90);
    let mid_flood = w.hydro_status(id).unwrap().flood_mass;
    assert!(mid_flood > 5.0, "should have taken on water: {mid_flood}");

    // 封堵破口，并确认船体保留已进水量、不再继续激增。
    w.edit(id, [0, 0, 0], Some(steel_plate())).unwrap();
    w.set_pose(id, &at(0.0, -3.7, 0.0)).unwrap();
    run(&mut w, &land, 60);
    let patched_flood = w.hydro_status(id).unwrap().flood_mass;
    assert!(
        patched_flood > mid_flood * 0.8 && patched_flood <= mid_flood + 1e-3,
        "patching should preserve existing water without further breach inflow: {mid_flood} -> {patched_flood}"
    );

    // 吊离水面后应排空至 0。
    let dry = Land::sky();
    w.set_pose(id, &at(0.0, 20.0, 0.0)).unwrap();
    run(&mut w, &dry, 300);
    assert_eq!(w.hydro_status(id).unwrap().flood_mass, 0.0);
    assert_eq!(w.status(id).unwrap().flood, 0.0);
}

#[test]
fn partial_flooding_reduces_gm_via_free_surface_effect() {
    let (land, mut w) = (Land::sea(), world());
    let hull = open_barge(5, 5, 11, steel_plate());
    let id_dry = w.add(hull.clone(), &at(-20.0, -3.5, 0.0)).unwrap();
    let id_fs = w.add(hull, &at(20.0, -3.5, 0.0)).unwrap();
    w.step(&land);
    let gm_dry = w.hydro_status(id_dry).unwrap().gm_transverse;
    // 用读档记忆注入约 20% 舱内进水（模拟 1 层自由液面）。
    let mut mem = w.memory(id_fs).unwrap();
    for f in &mut mem.flood {
        *f = 0.2;
    }
    w.recall(id_fs, &mem);
    w.step(&land);
    let gm_fs = w.hydro_status(id_fs).unwrap().gm_transverse;
    assert!(
        gm_fs < gm_dry - 0.5,
        "free-surface effect must significantly reduce GM: dry={gm_dry}, flooded={gm_fs}"
    );
}

#[test]
fn non_watertight_wall_does_not_seal_hold() {
    let leaky = Cell::block(1.0, 60.0).with_physics(1.0, 1.05, false);
    let g = open_barge(2, 2, 3, leaky);
    assert!(
        rooms(&g).is_empty(),
        "non-watertight cells must not form a sealed hold"
    );
}
