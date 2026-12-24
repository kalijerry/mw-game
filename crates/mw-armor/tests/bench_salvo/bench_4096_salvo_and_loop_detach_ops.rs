//! 从 `bench_salvo` 拆出：`bench_4096_salvo_and_loop_detach`。

use super::*;

#[test]
#[ignore]
fn bench_4096_salvo_and_loop_detach() {
    let def_b = ArmorBudgetConfig::default();
    let tight_b = ArmorBudgetConfig {
        max_propagation_hops: 4,
        max_visited_edges: 32,
        max_seams_severed_per_step: 8,
        ..def_b
    };
    let tuning = ArmorTuning::default();

    let t0 = Instant::now();
    let deck = compile_topology(&hull(false), &def_b).unwrap();
    let deck_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let t1 = Instant::now();
    let lay = compile_topology(&hull(true), &def_b).unwrap();
    let lay_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let opt = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    println!("=== mw-armor 4096-cell benchmark ===");
    println!(
        "arch={} os={} opt={opt}",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    report_topo("deck(64x64)", &deck, deck_ms);
    report_topo("layered(32x32x4)", &lay, lay_ms);
    println!(
        "dormant ArmorState mem={} B",
        est_state_bytes(&ArmorState::new())
    );

    let d_ctx = step_ctx([32.0, 0.5, 32.0]);
    let l_ctx = step_ctx([16.0, 2.0, 16.0]);

    let (mut ds, mut sd) = (ArmorState::new(), Vec::with_capacity(10_000));
    for _ in 0..10_000 {
        let t = Instant::now();
        let rep = ArmorSolver::step(d_ctx, &mut ds, &deck, &[], &def_b, &tuning);
        sd.push(t.elapsed().as_nanos());
        assert!(rep.skipped_dormant);
    }
    print_stats("dormant_skip(4096)", &mut sd);

    let ap = [ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: [32.5, 4.0, 32.5],
        ray_dir: [0.0, -1.0, 0.0],
        impulse_mag: 6.0,
        penetration: 1.5,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    }];
    let ap_l = [ShellImpact {
        ray_origin: [16.5, 6.0, 16.5],
        ..ap[0]
    }];
    let m_ap = bench_case(
        "single_ap(deck,def)",
        d_ctx,
        &deck,
        &ap,
        &def_b,
        &tuning,
        200,
    );
    let _ = bench_case(
        "single_ap(lay,def)",
        l_ctx,
        &lay,
        &ap_l,
        &def_b,
        &tuning,
        200,
    );
    let _ = bench_case(
        "single_ap(lay,tight)",
        l_ctx,
        &lay,
        &ap_l,
        &tight_b,
        &tuning,
        200,
    );

    let (sv_d, sv_l) = (make_salvo(14.0, 8.0, 4.0), make_salvo(7.0, 4.0, 6.0));
    let m_sd = bench_case(
        "salvo_16(deck,def)",
        d_ctx,
        &deck,
        &sv_d,
        &def_b,
        &tuning,
        50,
    );
    let _ = bench_case(
        "salvo_16(deck,tight)",
        d_ctx,
        &deck,
        &sv_d,
        &tight_b,
        &tuning,
        50,
    );
    let m_sl = bench_case("salvo_16(lay,def)", l_ctx, &lay, &sv_l, &def_b, &tuning, 25);
    let _ = bench_case(
        "salvo_16(lay,tight)",
        l_ctx,
        &lay,
        &sv_l,
        &tight_b,
        &tuning,
        25,
    );

    let ring: Vec<SeamId> = deck
        .seams()
        .iter()
        .filter(|e| {
            (e.cell_a[2] == 31 && e.cell_b[2] == 32) || (e.cell_b[2] == 31 && e.cell_a[2] == 32)
        })
        .map(|e| e.id)
        .collect();
    assert_eq!(ring.len(), 64);
    let (mut s_det, mut frags) = (Vec::with_capacity(100), 0);
    for _ in 0..100 {
        let mut s = ArmorState::new();
        for &sid in &ring[..63] {
            s.mark_seam_severed(sid);
        }
        s.enqueue_unzip(ring[63]);
        let t = Instant::now();
        let rep = ArmorSolver::step(d_ctx, &mut s, &deck, &[], &def_b, &tuning);
        s_det.push(t.elapsed().as_nanos());
        frags = rep.detached_fragments.len();
    }
    print_stats("ring_detach(deck,def)", &mut s_det);
    println!(
        "state mem: ap={:.1} KiB salvo_deck={:.1} KiB salvo_lay={:.1} KiB frags={frags}",
        m_ap as f64 / 1024.0,
        m_sd as f64 / 1024.0,
        m_sl as f64 / 1024.0,
    );
}
