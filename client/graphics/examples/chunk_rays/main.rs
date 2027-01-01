//! 在隔离设备上对照生产区块网格的 CPU 与硬件最近面查询。
use std::time::Instant;

use geometry::BuildStats;
use gpu::{wait, Gpu};
use reference::{compare, Hit, Ray};
use scene::Scene;

mod geometry;
mod gpu;
mod reference;
mod scene;

fn main() -> Result<(), String> {
    let (mut require_gpu, mut without_query) = (false, false);
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--require-gpu" => require_gpu = true,
            "--without-query" => without_query = true,
            _ => {
                return Err(format!(
                    "未知参数 {arg}；支持 --require-gpu 或 --without-query"
                ))
            }
        }
    }

    let mut gpu = match Gpu::connect(without_query) {
        Ok(gpu) => Some(gpu),
        Err(reason) if require_gpu => return Err(reason),
        Err(reason) => {
            println!("路径=cpu 回退原因={reason}");
            None
        }
    };
    let mut scene = Scene::new();
    let rays = scene::rays();

    let miss = Hit::MISS;
    let near = Hit::new(501., 0);
    let far = Hit::new(594., 6);
    let before = [near, near, far, miss, miss];
    verify(
        "初建",
        &scene,
        &rays,
        &before,
        gpu.as_mut(),
        Some((8, 0, 0)),
    )?;
    verify("静止", &scene, &rays, &before, gpu.as_mut(), None)?;

    scene.remove_near_target();
    let after_edit = [far, miss, far, miss, miss];
    verify(
        "挖掉方块",
        &scene,
        &rays,
        &after_edit,
        gpu.as_mut(),
        Some((1, 7, 0)),
    )?;

    scene.unload_far_chunk();
    let after_unload = [miss, miss, miss, miss, Hit::new(0.5, 6)];
    verify(
        "卸载区块",
        &scene,
        &rays,
        &after_unload,
        gpu.as_mut(),
        Some((2, 5, 1)),
    )?;
    Ok(())
}

fn verify(
    phase: &str,
    scene: &Scene,
    rays: &[Ray],
    manually_checked: &[Hit],
    gpu: Option<&mut Gpu>,
    expected_build: Option<(usize, usize, usize)>,
) -> Result<(), String> {
    let start = Instant::now();
    let reference = reference::trace(&scene.chunks, rays);
    let cpu_ms = start.elapsed().as_secs_f64() * 1000.;
    compare(
        phase,
        manually_checked,
        &reference[..manually_checked.len()],
    )?;
    let hits = reference
        .iter()
        .filter(|hit| hit.instance != u32::MAX)
        .count();
    println!(
        "{phase} 区块={} 命中={hits} 未命中={} cpu_reference_ms={cpu_ms:.3}",
        scene.chunks.len(),
        reference.len() - hits,
    );

    if let Some(gpu) = gpu {
        let build = gpu.geometry.sync(&gpu.device, &gpu.queue, &scene.chunks)?;
        check_build(phase, build, expected_build)?;
        let start = Instant::now();
        let actual = gpu.trace(rays)?;
        let query_ms = start.elapsed().as_secs_f64() * 1000.;
        compare(phase, &reference, &actual)?;
        println!("{phase} hardware_query_readback_ms={query_ms:.3} 校验通过");
    }
    Ok(())
}

fn check_build(
    phase: &str,
    build: Option<BuildStats>,
    expected: Option<(usize, usize, usize)>,
) -> Result<(), String> {
    let observed = build.as_ref().map(|b| (b.rebuilt, b.reused, b.removed));
    if observed != expected {
        return Err(format!(
            "{phase} 更新结果（重建、复用、卸载）期望 {expected:?}，实际 {observed:?}"
        ));
    }
    if let Some(b) = build {
        println!(
            "{phase} blas_rebuilt={} reused={} removed={} input_bytes={} build_wait_ms={:.3}",
            b.rebuilt,
            b.reused,
            b.removed,
            b.input_bytes,
            b.elapsed.as_secs_f64() * 1000.,
        );
    } else {
        println!("{phase} 复用加速结构，无提交");
    }
    Ok(())
}
