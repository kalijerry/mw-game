//! 4096 格满载载具齐射与结构环断开性能基准（S08 / #3583）。
//!
//! 标记 `#[ignore]` 免拖慢常规单测；按以下命令行实跑：
//! `cargo test --release --locked -p mw-armor --test bench_salvo -- --ignored --nocapture`
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::solver::{ArmorSolver, StepContext};
use mw_armor::{
    compile_topology, ArmorBudgetConfig, ArmorState, ArmorTopology, ArmorTuning, CellDamage,
    CellInput, SeamId, StripAxis,
};
use mw_physics::{ArmorMaterialDef, MaterialId};
use std::mem::{size_of, size_of_val};
use std::time::Instant;

const DT: f32 = 1.0 / 120.0;

fn step_ctx(com: [f32; 3]) -> StepContext {
    StepContext {
        dt: DT,
        root_cell: [0, 0, 0],
        center_of_mass: com,
    }
}

fn steel(cell: [i32; 3], axis: StripAxis) -> CellInput {
    CellInput {
        cell,
        material: MaterialId::new("steel").expect("合法材料 ID"),
        axis,
        plate_normal: [0, 1, 0],
        thickness: 1.0,
        armor_def: ArmorMaterialDef::baseline_steel(),
    }
}

fn hull(layered: bool) -> Vec<CellInput> {
    let mut out = Vec::with_capacity(4096);
    let (ys, n) = if layered { (4, 32) } else { (1, 64) };
    for y in 0..ys {
        let axis = [StripAxis::X, StripAxis::Z][y as usize % 2];
        for z in 0..n {
            for x in 0..n {
                out.push(steel([x, y, z], axis));
            }
        }
    }
    out
}

fn pct_us(samples: &mut [u128], num: usize) -> f64 {
    samples.sort_unstable();
    samples[((samples.len() - 1) * num) / 100] as f64 / 1000.0
}

fn est_topo_bytes(topo: &ArmorTopology) -> usize {
    let strips = size_of_val(topo.strips())
        + topo
            .strips()
            .iter()
            .map(|s| size_of_val(s.cells.as_slice()) + size_of_val(s.anchor_ids.as_slice()))
            .sum::<usize>();
    let n = topo.cell_count();
    let maps = n * (size_of::<[i32; 3]>() + 44) + topo.seams().len() * 2 * size_of::<SeamId>();
    size_of::<ArmorTopology>()
        + strips
        + size_of_val(topo.seams())
        + size_of_val(topo.anchors())
        + maps
}

fn est_state_bytes(s: &ArmorState) -> usize {
    let cell_b = size_of::<[i32; 3]>() + size_of::<CellDamage>() + 16;
    let seam_b = size_of::<SeamId>() + 16;
    size_of::<ArmorState>()
        + s.damaged_cell_count() * cell_b
        + s.damaged_seam_count() * (seam_b + size_of::<u16>())
        + s.severed_seam_count() * seam_b
        + s.buckled_strips().len() * (size_of::<u32>() + 16)
        + size_of_val(s.pending_unzip())
        + s.dirty_cells().len() * (size_of::<[i32; 3]>() + 16)
        + s.dirty_seams().len() * seam_b
}

fn print_stats(label: &str, samples: &mut [u128]) {
    let (p50, p99) = (pct_us(samples, 50), pct_us(samples, 99));
    let max = *samples.last().unwrap_or(&0) as f64 / 1000.0;
    println!(
        "{label:<28} n={:<5} p50={p50:>9.2} us  p99={p99:>9.2} us  max={max:>9.2} us",
        samples.len()
    );
}

fn bench_case(
    label: &str,
    ctx: StepContext,
    topo: &ArmorTopology,
    hits: &[ShellImpact],
    budget: &ArmorBudgetConfig,
    tuning: &ArmorTuning,
    iters: usize,
) -> usize {
    let (mut samples, mut mem) = (Vec::with_capacity(iters), 0);
    for _ in 0..iters {
        let mut s = ArmorState::new();
        let t = Instant::now();
        let _ = ArmorSolver::step(ctx, &mut s, topo, hits, budget, tuning);
        samples.push(t.elapsed().as_nanos());
        mem = est_state_bytes(&s);
    }
    print_stats(label, &mut samples);
    mem
}

fn make_salvo(step: f32, off: f32, y: f32) -> Vec<ShellImpact> {
    (0..16)
        .map(|i| {
            let (kind, dir, br) = match i % 3 {
                0 => (ShellKind::Ap, [0.0, -1.0, 0.0], 0.0),
                1 => (ShellKind::He, [0.0, -1.0, 0.0], 2.5),
                _ => (ShellKind::Shock, [0.8, -0.6, 0.0], 0.0),
            };
            ShellImpact {
                kind,
                ray_origin: [
                    off + (i % 4) as f32 * step + 0.5,
                    y,
                    off + (i / 4) as f32 * step + 0.5,
                ],
                ray_dir: dir,
                impulse_mag: 6.0,
                penetration: 1.5,
                blast_radius: br,
                contact_duration_s: 0.015,
            }
        })
        .collect()
}

fn report_topo(name: &str, topo: &ArmorTopology, ms: f64) {
    println!(
        "{name:<18} cells={} strips={} seams={} anchors={} compile={ms:.2} ms mem={:.1} KiB",
        topo.cell_count(),
        topo.strips().len(),
        topo.seams().len(),
        topo.anchors().len(),
        est_topo_bytes(topo) as f64 / 1024.0
    );
}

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
