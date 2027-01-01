//! 给异步管线留出预热时间，以实际硬件通道标记核对盏灯测试。
use std::fmt::Write;
use std::time::{Duration, Instant};

use super::{shot, wall_frame, Renderer};

pub(super) fn wait_for_hardware(renderer: &mut Renderer, samples: &mut String) {
    let features = renderer.voxels().unwrap().1.features();
    let capable = features.contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
        && renderer.grid_writer().unwrap().range().outer == 0;
    if std::env::var_os("MW_RAY_FIXTURE_REQUIRE_ACTIVE").is_some() {
        assert!(capable, "本设备或网格设置未启用硬件灯光查询");
    }
    if !capable {
        return;
    }

    let deadline = Instant::now() + Duration::from_secs(30);
    for i in 0.. {
        let _ = renderer.take_gpu_timings();
        let started = Instant::now();
        shot(renderer, wall_frame(), None);
        renderer.wait_idle().unwrap();
        if let Some((gpu, steps)) = renderer.take_gpu_timings() {
            if let Some(build) = steps.iter().find(|step| step.name == "lamp ray build") {
                let light = steps.iter().find(|step| step.name == "light").unwrap().ms;
                let cache = steps
                    .iter()
                    .find(|step| step.name == "lamp ray cache")
                    .map_or(0., |step| step.ms);
                let wall = started.elapsed().as_secs_f64() * 1000.;
                writeln!(
                    samples,
                    "ray-warmup,{i},{wall:.6},{gpu:.6},{light:.6},{:.6},{cache:.6}",
                    build.ms
                )
                .unwrap();
                return;
            }
        }
        assert!(Instant::now() < deadline, "未测到硬件灯光构建通道");
        std::thread::sleep(Duration::from_millis(8));
    }
}
