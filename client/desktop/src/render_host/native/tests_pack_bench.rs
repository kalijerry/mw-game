//! 区块网格打包吞吐、每帧上传预算 P50/P99 与峰值上传字节数的可复现对照基准。
use super::{
    budget::UploadBudget,
    pack::Packer,
    tests_pack::{make_mesh, ref_pack},
    world::World,
};
use glam::DVec3;
use mw_scene::delivery::{Batch, Catalog, Changes};
use std::time::Instant;

fn run_world_case(
    label: &str,
    batches: &[Batch],
    calm_frames: usize,
    total_verts: u64,
    total_bytes: u64,
    mut world: World,
) {
    let (mut times, mut total_ms, mut peak_bytes) = (Vec::new(), 0.0, 0u64);
    for batch in batches {
        let t = Instant::now();
        assert!(world.apply_at(DVec3::ZERO, batch));
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        total_ms += ms;
        times.push(ms);
        peak_bytes = peak_bytes.max(world.geometry.static_bytes);
        world.geometry.clear_pending();
        for _ in 0..calm_frames {
            let tc = Instant::now();
            world.drain_uploads(DVec3::ZERO, false);
            let cms = tc.elapsed().as_secs_f64() * 1000.0;
            total_ms += cms;
            times.push(cms);
            peak_bytes = peak_bytes.max(world.geometry.static_bytes);
            world.geometry.clear_pending();
        }
    }
    while world.has_pending_uploads() {
        let tc = Instant::now();
        world.drain_uploads(DVec3::ZERO, false);
        let cms = tc.elapsed().as_secs_f64() * 1000.0;
        total_ms += cms;
        times.push(cms);
        peak_bytes = peak_bytes.max(world.geometry.static_bytes);
        world.geometry.clear_pending();
    }
    let expected: usize = batches.iter().map(|b| b.changes.meshes.len()).sum();
    assert_eq!(world.resident(), expected);
    print_stats(label, times, total_ms, total_verts, total_bytes, peak_bytes);
}

fn print_stats(label: &str, mut times: Vec<f64>, total_ms: f64, verts: u64, bytes: u64, peak: u64) {
    times.sort_by(f64::total_cmp);
    let at = |p: f64| times[((times.len() as f64 * p) as usize).min(times.len() - 1)];
    let mv = verts as f64 / (total_ms / 1000.0) / 1e6;
    let mb = bytes as f64 / (total_ms / 1000.0) / (1024.0 * 1024.0);
    let peak_mib = peak as f64 / (1024.0 * 1024.0);
    println!(
        "{label:24} total={total_ms:6.2}ms n={:3} p50={:5.2}ms p99={:5.2}ms max={:5.2}ms peak_upload={peak_mib:5.2}MiB {mv:6.1}Mv/s {mb:6.1}MiB/s",
        times.len(),
        at(0.5),
        at(0.99),
        times[times.len() - 1],
    );
}

fn build_workload(bursts: usize, per_burst: usize, quads: usize) -> (Vec<Batch>, u64, u64) {
    let (mut batches, mut catalog, mut verts, mut bytes) =
        (Vec::new(), Catalog::default(), 0u64, 0u64);
    for b in 0..bursts {
        let meshes: Vec<_> = (0..per_burst)
            .map(|i| {
                make_mesh(
                    [(b * per_burst + i) as i64, 0, 0],
                    1,
                    quads,
                    (b * 1000 + i) as u32,
                )
            })
            .collect();
        for m in &meshes {
            let v = (m.opaque.vertices.len() + m.translucent.vertices.len()) as u64;
            let idx = (m.opaque.indices.len() + m.translucent.indices.len()) as u64;
            verts += v;
            bytes += v * 20 + idx * 4;
        }
        batches.push(catalog.publish(
            1,
            Changes {
                meshes,
                ..Default::default()
            },
            Clone::clone,
        ));
    }
    (batches, verts, bytes)
}

#[test]
#[ignore = "可复现吞吐与分位数对照基准"]
fn bench_pack_and_budget_comparison() {
    let (batches, verts, bytes) = build_workload(12, 96, 400);
    let calm = 4usize;
    let (mut ref_times, mut ref_total, mut ref_peak) = (Vec::new(), 0.0, 0u64);
    for batch in &batches {
        let mut frame_bytes = 0u64;
        let t = Instant::now();
        for m in &batch.changes.meshes {
            let (a, b) = (ref_pack(&m.opaque), ref_pack(&m.translucent));
            frame_bytes +=
                (a.len() + b.len() + m.opaque.indices.len() + m.translucent.indices.len()) as u64
                    * 4;
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        ref_total += ms;
        ref_peak = ref_peak.max(frame_bytes);
        ref_times.push(ms);
        ref_times.extend(std::iter::repeat_n(0.0, calm));
    }
    println!("=== burst: 12 x 96 chunks x 2000 verts ===");
    print_stats(
        "ref-bytes-serial",
        ref_times,
        ref_total,
        verts,
        bytes,
        ref_peak,
    );
    run_world_case(
        "direct-serial-unlim",
        &batches,
        calm,
        verts,
        bytes,
        World::with_config(Packer::new(1), UploadBudget::unlimited()),
    );
    run_world_case(
        "direct-4t-unlim",
        &batches,
        calm,
        verts,
        bytes,
        World::with_config(Packer::new(4), UploadBudget::unlimited()),
    );
    run_world_case(
        "direct-4t-budget-24c2m",
        &batches,
        calm,
        verts,
        bytes,
        World::with_config(Packer::new(4), UploadBudget::default_budget()),
    );

    let (steady, s_verts, s_bytes) = build_workload(20, 8, 400);
    println!("=== steady: 20 x 8 chunks x 2000 verts (zero-clone fast path) ===");
    run_world_case(
        "steady-4t-unlim",
        &steady,
        0,
        s_verts,
        s_bytes,
        World::with_config(Packer::new(4), UploadBudget::unlimited()),
    );
    run_world_case(
        "steady-4t-budget-24c2m",
        &steady,
        0,
        s_verts,
        s_bytes,
        World::with_config(Packer::new(4), UploadBudget::default_budget()),
    );
}
