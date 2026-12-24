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
mod bench_4096_salvo_and_loop_detach_ops;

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
