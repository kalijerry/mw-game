//! `mw-thermal` 热力发电链路集成测试：
//! 覆盖锅炉→汽轮机/基础蒸汽机耦合守恒、余热锅炉与水轮机联动、
//! 叶轮寿命与换装、编解码跨类型拒收与不变量校验、粗细步长确定性及 64 位远坐标 `Coord`。

use std::collections::BTreeMap;

use mw_thermal::hrsg::{Hrsg, Pressure, STEAM_ML_PER_POWER};
use mw_thermal::{
    brick_boiler, efficiency_permille, water_output_cu, Boiler, BoilerIo, Cu, DecodeError, Rotor,
    SteamEngine, SuperheatSpec, Turbine, TurbineIo, GRAND_ROTOR, ROTORS, SMALL_BOILER,
};

type Coord = i64;

fn put_word(buf: &mut [u8], offset: usize, value: u64) {
    buf[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn bad_word(base: &[u8], offset: usize, value: u64) -> Vec<u8> {
    let mut bad = base.to_vec();
    put_word(&mut bad, offset, value);
    bad
}

fn boiler_io(flow: u64, room_ml: u64) -> BoilerIo {
    BoilerIo {
        water_ml_s: flow,
        steam_room_ml: room_ml,
        steam_wanted_ml_s: flow,
        fuel_mheat: 1_000_000_000,
    }
}

fn turbine_io(valve: u64, tank: u64, up: u64, cap: u64, room: u64) -> TurbineIo {
    TurbineIo {
        valve_ml_s: valve,
        steam_in_tank_ml: tank,
        upstream_ml_s: up,
        load_units_s: cap,
        port_cap: cap,
        water_room_ml: room,
    }
}

#[test]
fn boiler_feeds_turbine_with_steam_and_condensate_conservation() {
    let run = |steps: &[u64]| {
        let mut boiler = Boiler::new(brick_boiler(7));
        boiler.advance(100_000, &boiler_io(420, 100_000));
        assert_eq!(boiler.heat_permille(), 1_000);
        let mut turbine = Turbine::new(ROTORS[1]);
        let (mut tank, mut fresh, mut cond, mut reused, mut c_out_sum) =
            (0u64, 0u64, 0u64, 0u64, 0u64);
        let (mut b_sum, mut t_sum, mut e_sum, mut f_sum) = (0u64, 0u64, 0u64, 0u64);
        for &dt in steps {
            let b_out = boiler.advance(dt, &boiler_io(400, 10_000));
            assert_eq!(b_out.steam_ml, b_out.water_used_ml);
            b_sum += b_out.steam_ml;
            f_sum += b_out.fuel_used_mheat;
            let r = cond.min(b_out.water_used_ml);
            cond -= r;
            reused += r;
            fresh += b_out.water_used_ml - r;
            tank += b_out.steam_ml;
            let t_out = turbine.advance(dt, &turbine_io(400, tank, 0, 500, 100_000));
            tank = t_out.steam_left_ml;
            cond += t_out.water_out_ml;
            c_out_sum += t_out.water_out_ml;
            t_sum += t_out.steam_used_ml;
            e_sum += t_out.energy_mu;
        }
        assert_eq!(b_sum, t_sum + tank);
        assert_eq!(fresh + reused, b_sum);
        assert_eq!(reused + cond, c_out_sum);
        (
            boiler.encode(),
            turbine.encode(),
            b_sum,
            t_sum,
            e_sum,
            f_sum,
            c_out_sum,
        )
    };
    let a = run(&[1_000; 10]);
    assert_eq!(a, run(&[250; 40]));
    assert!(a.4 > 0);
}

#[test]
fn starter_boiler_feeds_steam_engine_with_split_invariance() {
    let run = |dt: u64| {
        let mut boiler = Boiler::new(SMALL_BOILER);
        boiler.advance(100_000, &boiler_io(20, 10_000));
        let mut engine = SteamEngine::default();
        let (mut tank, mut used, mut energy) = (0u64, 0u64, 0u64);
        for _ in 0..(10_000 / dt) {
            let b_out = boiler.advance(dt, &boiler_io(20, 1_000));
            assert_eq!(b_out.steam_ml, b_out.water_used_ml);
            tank += b_out.steam_ml;
            let (e_mu, s_used) = engine.advance(dt, 10, tank);
            tank -= s_used;
            used += s_used;
            energy += e_mu;
        }
        (boiler.encode(), engine.encode(), energy, used, tank)
    };
    assert_eq!(run(1_000), run(200));
    assert_eq!(run(1_000), run(100));
}

#[test]
fn hrsg_and_water_wheel_wire_with_turbine_cycle() {
    let mut single = Hrsg::cold(Pressure::Single);
    let mut double = Hrsg::cold(Pressure::Double);
    let mut triple = Hrsg::cold(Pressure::Triple);
    for s in 1..=300 {
        let (e1, h1) = single.step(s, 200, 25);
        let (e2, h2) = double.step(s, 200, 25);
        let (e3, h3) = triple.step(s, 200, 25);
        if s >= Pressure::Single.warm_s() {
            assert_eq!((e1 + h1, h1), (60, 25));
        }
        if s >= Pressure::Double.warm_s() {
            assert_eq!((e2 + h2, h2), (80, 25));
        }
        if s >= Pressure::Triple.warm_s() {
            assert_eq!((e3 + h3, h3, h3 * STEAM_ML_PER_POWER), (92, 25, 500));
        }
    }
    let before = single.warmth_s;
    assert_eq!(single.step(301, 0, 10), (0, 0));
    assert_eq!(single.warmth_s, before);
    assert_eq!(single.step(302, 0, 10), (0, 0));
    assert_eq!(single.warmth_s, before - 1);
    assert_eq!(water_output_cu(120, 12), water_output_cu(120, 9));
    assert_eq!(water_output_cu(120, 9), 1_080);
    assert_eq!(water_output_cu(Cu::MAX / 4, 9), Cu::MAX);
}

#[test]
fn rotor_swap_resets_wear_and_efficiency_rules() {
    let mut t = Turbine::new(ROTORS[0]);
    let io = turbine_io(200, 0, 200, 500, u64::MAX);
    t.advance(19 * 3_600_000, &io);
    assert!(!t.worn() && t.wear_warning());
    t.advance(3_600_000, &io);
    assert!(t.worn() && !t.wear_warning());
    for r in ROTORS {
        assert_eq!(
            efficiency_permille(&r, r.best_ml_s, true),
            efficiency_permille(&r, r.best_ml_s, false) / 2
        );
    }
    let zero = Rotor {
        id: "zero",
        best_ml_s: 0,
        peak_permille: 900,
        life_s: 1,
    };
    assert_eq!(efficiency_permille(&zero, 10, false), 0);
    t.swap_rotor(ROTORS[2]);
    assert_eq!((t.rotor(), t.run_ms(), t.worn()), (ROTORS[2], 0, false));
    let mut plain = Turbine::new(GRAND_ROTOR);
    let mut superheated = Turbine::new(GRAND_ROTOR);
    superheated.superheat = Some(SuperheatSpec {
        boost_permille: 1_150,
        extra_heat_per_ml: 12,
    });
    let gio = turbine_io(32_000, 100_000, 0, 20_000, 100_000);
    assert_eq!(plain.advance(1_000, &gio), superheated.advance(1_000, &gio));
    assert_eq!(Turbine::decode(&superheated.encode()), Ok(superheated));
}

#[test]
fn codec_rejects_cross_type_tags_and_bad_invariants() {
    let bb = Boiler::new(SMALL_BOILER).encode();
    let eb = SteamEngine::default().encode();
    let tb = Turbine::new(ROTORS[0]).encode();
    let inv = Some(DecodeError::Invalid);
    assert_eq!(Turbine::decode(&bb).err(), inv);
    assert_eq!(SteamEngine::decode(&bb).err(), inv);
    assert_eq!(Boiler::decode(&tb).err(), inv);
    assert_eq!(SteamEngine::decode(&tb).err(), inv);
    assert_eq!(Boiler::decode(&eb).err(), inv);
    assert_eq!(Turbine::decode(&eb).err(), inv);
    for val in [0u8, 10u8] {
        let mut bad = bb.clone();
        bad[2] = val;
        assert_eq!(Boiler::decode(&bad).err(), inv);
    }
    for (off, val) in [
        (3, 1_000_005),
        (3, 17),
        (11, 2_000_000_000),
        (19, SMALL_BOILER.efficiency_pct * 40_000),
    ] {
        assert_eq!(Boiler::decode(&bad_word(&bb, off, val)).err(), inv);
    }
    assert_eq!(SteamEngine::decode(&bad_word(&eb, 2, 250)).err(), inv);
    let mut bad_r = tb.clone();
    bad_r[2] = ROTORS.len() as u8 + 1;
    assert_eq!(Turbine::decode(&bad_r).err(), inv);
    for (off, val) in [(11, 2_000), (19, 1_000), (27, 1_000), (35, 10_000)] {
        assert_eq!(Turbine::decode(&bad_word(&tb, off, val)).err(), inv);
    }
    let mut bad_flag = tb;
    bad_flag[43] = 2;
    assert_eq!(Turbine::decode(&bad_flag).err(), inv);
}

#[test]
fn far_coord_stations_match_under_coarse_and_fine_steps() {
    let coords: [(Coord, Coord); 4] = [
        (Coord::MIN + 1, Coord::MAX - 1),
        (-1_000_000_000_000, 2_000_000_000_000),
        (0, 0),
        (Coord::MAX - 1, Coord::MIN + 1),
    ];
    let step_all = |steps: &[u64], reload: bool| {
        let mut stations = BTreeMap::new();
        for (i, &pos) in coords.iter().enumerate() {
            let mut boiler = Boiler::new(brick_boiler(2 + i as u32));
            boiler.advance(100_000, &boiler_io(500, 100_000));
            stations.insert(pos, (boiler, Turbine::new(ROTORS[i]), 0u64));
        }
        for &dt in steps {
            for (_pos, (boiler, turbine, energy)) in stations.iter_mut() {
                let b_out = boiler.advance(dt, &boiler_io(120, 10_000));
                let t_io = turbine_io(120, b_out.steam_ml, 0, 200, 100_000);
                *energy += turbine.advance(dt, &t_io).energy_mu;
                if reload {
                    *boiler = Boiler::decode(&boiler.encode()).unwrap();
                    *turbine = Turbine::decode(&turbine.encode()).unwrap();
                }
            }
        }
        stations
            .into_iter()
            .map(|(k, (b, t, e))| (k, b.encode(), t.encode(), e))
            .collect::<Vec<_>>()
    };
    let coarse = step_all(&[1_000; 5], false);
    let fine = step_all(
        &[100, 150, 250, 500, 200, 300, 500, 1_000, 400, 600, 1_000],
        true,
    );
    assert_eq!(coarse.len(), 4);
    assert_eq!(coarse, fine);
}
