//! `mw-gridstore` 储能阵列、母线、储能柜、氢储能、抽水蓄能与编解码的集成接线测试。

use mw_gridstore::*;

fn patch(mut bytes: Vec<u8>, off: usize, data: &[u8]) -> Vec<u8> {
    bytes[off..off + data.len()].copy_from_slice(data);
    bytes
}

#[test]
fn array_port_validation_broken_guard_and_codec_rejection() {
    let mut a = Array::new(12);
    assert_eq!(a, Array::new(7));
    assert_eq!(a.add_unit(3), Err(ArrayError::Broken));
    assert_eq!(a.connect_port(2, 3, 2), Err(ArrayError::PortTierMismatch));
    assert_eq!(a.connect_port(2, 0, 2), Err(ArrayError::PortTierMismatch));
    assert_eq!(a.connect_port(8, 1, 8), Err(ArrayError::PortTierMismatch));
    assert_eq!(a.view(0, 0).hold_ms_full, None);
    assert_eq!(a.view(10, 0).time_to_full_or_empty_ms, None);

    a.add_unit(0).unwrap();
    a.add_unit(2).unwrap();
    a.add_port(4, 1).unwrap();
    a.set_stored_mu(1_000_000);
    a.set_broken(true);
    assert_eq!(a.add_unit(0), Err(ArrayError::Broken));
    assert_eq!(a.add_port(1, 1), Err(ArrayError::Broken));
    assert_eq!(a.view(50, 0).max_charge, 0);
    assert_eq!(a.view(50, 0).time_to_full_or_empty_ms, None);

    let encoded = a.encode();
    assert_eq!(Array::decode(&encoded).unwrap(), a);
    // shell > 7, invalid broken flag, shell below unit min_shell, stored > capacity, wrong tag
    for bad in [
        patch(encoded.clone(), 2, &[8]),
        patch(encoded.clone(), 3, &[2]),
        patch(encoded.clone(), 2, &[5]),
        patch(encoded.clone(), 4, &(a.capacity_mu() + 1).to_le_bytes()),
        Cabinet::new(CABINETS[0]).encode(),
    ] {
        assert_eq!(Array::decode(&bad), Err(DecodeError::Invalid));
    }
}

#[test]
fn busbar_levels_and_limit_attribution() {
    assert_eq!(BUSBAR_SEGMENT_MAX, 64);
    let caps: Vec<_> = (0..=4).map(busbar_capacity).collect();
    assert_eq!(caps, [0, 3_000, 30_000, 300_000, 0]);
    let tiers: Vec<_> = (0..=4).map(busbar_unlock_tier).collect();
    assert_eq!(tiers, [0, 4, 6, 7, 0]);
    for tier in 0..=7 {
        assert_eq!(terminal_cap(tier), port_cap(tier, 4));
    }
    let ok = bus_flow(1_000, 1_000, 3_000, &[400, 600]);
    assert_eq!(
        (ok.granted, ok.bus_used, ok.limit),
        (vec![400, 600], 1_000, BusLimit::None)
    );
    // Batch 1 (700) exceeds cap (500) -> 0, batch 2 (300) still fits whole-batch.
    let lim_a = bus_flow(500, 900, 3_000, &[200, 700, 300]);
    assert_eq!(
        (lim_a.granted, lim_a.bus_used, lim_a.limit),
        (vec![200, 0, 300], 500, BusLimit::TerminalA)
    );
    let lim_b = bus_flow(900, 500, 3_000, &[400, 200]);
    assert_eq!(
        (lim_b.granted, lim_b.bus_used, lim_b.limit),
        (vec![400, 0], 400, BusLimit::TerminalB)
    );
    let lim_bus = bus_flow(9_000, 9_000, 3_000, &[2_000, 1_500, 1_000]);
    assert_eq!(
        (lim_bus.granted, lim_bus.bus_used, lim_bus.limit),
        (vec![2_000, 0, 1_000], 3_000, BusLimit::Bus)
    );
}

#[test]
fn cabinet_and_cell_transfer_and_codec_rejection() {
    let mut cab = Cabinet::new(CABINETS[1]); // cap 400_000_000 mu, port 90/ms
    assert_eq!(cab.transfer(0, 5_000, true), 0);
    assert_eq!(cab.transfer(10, 5_000, true), 900);
    assert_eq!(cab.stored_mu(), 900);
    assert_eq!(cab.transfer(20, 5_000, false), 900);
    assert_eq!(cab.stored_mu(), 0);

    cab.set_stored_mu(10_000_000);
    let mut cell = Cell {
        capacity_units: CELLS[0],
        stored_mu: 1_500_000,
    };
    assert_eq!(cab.fill_cell(&mut cell), 500_000);
    assert_eq!(cab.fill_cell(&mut cell), 0);
    assert_eq!((cab.stored_mu(), cell.stored_mu), (9_500_000, 2_000_000));

    let cab_bytes = cab.encode();
    assert_eq!(Cabinet::decode(&cab_bytes).unwrap(), cab);
    let cell_bytes = cell.encode();
    assert_eq!(Cell::decode(&cell_bytes).unwrap(), cell);
    for bad in [
        patch(cab_bytes.clone(), 2, &[4]),
        patch(cab_bytes.clone(), 3, &400_000_001u64.to_le_bytes()),
        cell_bytes.clone(),
    ] {
        assert_eq!(Cabinet::decode(&bad), Err(DecodeError::Invalid));
    }
    for bad in [
        cab_bytes,
        patch(cell_bytes.clone(), 2, &9_999u64.to_le_bytes()),
        patch(cell_bytes, 10, &(CELLS[0] * 1000 + 1).to_le_bytes()),
    ] {
        assert_eq!(Cell::decode(&bad), Err(DecodeError::Invalid));
    }
}

#[test]
fn hydrogen_chain_clamping_saturation_and_array_wiring() {
    let over = HydrogenChain {
        electrolyzer_permille: 1_500,
        cell_permille: 1_200,
    };
    assert_eq!(round_trip_permille(&over), 1_000);
    assert_eq!(hydrogen_energy_back(50_000, &over), 50_000);

    let zero = HydrogenChain {
        electrolyzer_permille: 0,
        cell_permille: 900,
    };
    assert_eq!(round_trip_permille(&zero), 0);
    assert_eq!(hydrogen_energy_back(50_000, &zero), 0);

    // Large input does not overflow or panic.
    let back_max = hydrogen_energy_back(u64::MAX, &CHAIN);
    assert_eq!(
        back_max,
        u64::MAX / 1_000_000 * 400_000 + (u64::MAX % 1_000_000) * 400_000 / 1_000_000
    );

    let mut src = Array::new(3);
    src.add_unit(0).unwrap();
    src.add_port(3, 1).unwrap();
    src.set_stored_mu(10_000_000);
    let mut dst = Array::new(3);
    dst.add_unit(0).unwrap();
    dst.add_port(3, 1).unwrap();

    let out = src.advance(1_000, 0, 270);
    let recovered = hydrogen_energy_back(out.discharged_mu, &CHAIN);
    assert!(recovered <= out.discharged_mu);
    assert_eq!(recovered, 108_000);
    let inp = dst.advance(1_000, recovered / 1_000, 0);
    assert_eq!(inp.charged_mu, recovered);
    assert_eq!(inp.leaked_mu, 999);
    assert_eq!(dst.stored_mu(), 107_001);
}

#[test]
fn pumped_priority_invalid_units_head_zero_and_codec_rejection() {
    let mut s = Station::new(200, 10, HeadPolicy::Recompute);
    s.set_water(100);
    let before = s.clone();
    let fake = Unit {
        tier: 2,
        port_cap: 90,
        efficiency_pct: 99,
        pump: true,
    };
    assert!(!s.set_units(&[PUMP_T2, fake]));
    assert_eq!(s, before);

    // When both pump supply and turbine demand are non-zero, discharge wins.
    let step = s.advance(100, 90, 90);
    assert_eq!(step.drawn_mu, 0);
    assert_eq!(step.delivered_mu, 9_000);
    assert_eq!(step.stored_delta_mu, -10_000);

    // Recompute keeps anchor water across temporary head == 0.
    let saved_mu = s.stored_mu();
    s.set_head(0);
    assert_eq!(s.advance(500, 90, 0), StationStep::default());
    assert_eq!(s.stored_mu(), 0);
    s.set_head(10);
    assert_eq!(s.stored_mu(), saved_mu);

    // BookKeep rejects stale anchor_head on decode and clamps on head == 0.
    let mut bk = Station::new(200, 10, HeadPolicy::BookKeep);
    bk.set_water(50);
    let bk_bytes = bk.encode();
    assert_eq!(Station::decode(&bk_bytes).unwrap(), bk);
    for bad in [
        patch(bk_bytes.clone(), 20, &0u64.to_le_bytes()),
        patch(bk_bytes.clone(), 20, &9u64.to_le_bytes()),
        patch(bk_bytes.clone(), 18, &[2]),
        patch(bk_bytes, 36, &u64::MAX.to_le_bytes()),
        Array::new(3).encode(),
    ] {
        assert_eq!(Station::decode(&bad), Err(DecodeError::Invalid));
    }

    bk.set_head(0);
    assert_eq!(bk.stored_mu(), 0);
    assert_eq!(Station::decode(&bk.encode()).unwrap(), bk);
}

#[test]
fn pumped_mixed_banks_coarse_fine_determinism_with_codec_checkpoints() {
    let mut base = Station::new(100, 10, HeadPolicy::BookKeep);
    assert!(base.set_units(&[PUMP_T4, PUMP_T2, TURBINE_T4, TURBINE_T2]));
    base.set_water(10);

    let mut coarse = base.clone();
    let mut fine = base.clone();
    let mut checkpointed = base;

    let total = 250u64;
    let c_step = coarse.advance(total, 0, 850);

    let mut f_delivered = 0u64;
    let mut f_delta = 0i64;
    for _ in 0..total {
        let q = fine.advance(1, 0, 850);
        f_delivered += q.delivered_mu;
        f_delta += q.stored_delta_mu;
    }

    let mut s_delivered = 0u64;
    let mut s_delta = 0i64;
    for dt in [37u64, 63, 1, 149] {
        let q = checkpointed.advance(dt, 0, 850);
        s_delivered += q.delivered_mu;
        s_delta += q.stored_delta_mu;
        checkpointed = Station::decode(&checkpointed.encode()).unwrap();
    }

    assert_eq!(
        (f_delivered, f_delta),
        (c_step.delivered_mu, c_step.stored_delta_mu)
    );
    assert_eq!(
        (s_delivered, s_delta),
        (c_step.delivered_mu, c_step.stored_delta_mu)
    );
    assert_eq!(coarse.encode(), fine.encode());
    assert_eq!(coarse.encode(), checkpointed.encode());
}

#[test]
fn cross_module_array_busbar_pumped_cabinet_conservation() {
    let mut arr = Array::new(3);
    arr.add_unit(0).unwrap();
    arr.add_port(3, 1).unwrap();
    arr.set_stored_mu(5_000_000);

    let out = arr.advance(1_000, 0, 270);
    let arr_after = arr.stored_mu();
    assert_eq!(5_000_000, arr_after + out.discharged_mu + out.leaked_mu);

    let flow = bus_flow(
        terminal_cap(3),
        terminal_cap(3),
        busbar_capacity(1),
        &[out.discharged_mu / 1_000],
    );
    assert_eq!(flow.limit, BusLimit::None);
    assert_eq!(flow.bus_used, 270);

    let mut pump = Station::new(100, 10, HeadPolicy::Recompute);
    assert!(pump.set_units(&[PUMP_T2, TURBINE_T2]));
    let p_step = pump.advance(1_000, flow.bus_used, 0);
    assert_eq!(p_step.drawn_mu, 90_000);
    let t_step = pump.advance(1_000, 0, 90);
    // 90_000 * 80% pump * 90% turbine = 64_800 mu
    assert_eq!(t_step.delivered_mu, 64_800);
    assert!(t_step.delivered_mu <= out.discharged_mu);

    let mut cab = Cabinet::new(CABINETS[0]);
    let deposited = cab.transfer(1_000, t_step.delivered_mu, true);
    assert_eq!(deposited, 30_000);
    let mut cell = Cell {
        capacity_units: CELLS[0],
        stored_mu: 0,
    };
    let filled = cab.fill_cell(&mut cell);
    assert_eq!(filled, 30_000);
    assert_eq!(cab.stored_mu() + cell.stored_mu, deposited);
}
