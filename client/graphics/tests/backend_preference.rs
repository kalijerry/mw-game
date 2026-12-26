//! 真实设备上验证桌面和跑分共用的后端选择，无可用设备时跳过。
use mw_graphics::{BackendPreference, Quality, Renderer};
use mw_scene::scene::Frame;

const SIZE: [u32; 2] = [320, 256];

fn draw(r: &mut Renderer) {
    let frame = Frame {
        eye: glam::DVec3::ZERO,
        forward: glam::Vec3::NEG_Z,
        up: glam::Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        moving: &[],
        revision: 1,
        fov: 60.,
        far: 200.,
    };
    r.keep_offscreen_target();
    let ctx = egui::Context::default();
    let out = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, out, None).expect("离屏绘制");
    r.wait_idle().expect("等待绘制完成");
}

/// 选择 DX12 不等于兼容模式。按实际适配器的两种附件格式核对多重采样。
#[cfg(windows)]
fn check_dx12_samples(r: &Renderer) {
    let gpu = r.gpu_report();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
    let adapter = adapters
        .iter()
        .find(|a| {
            let info = a.get_info();
            (info.vendor, info.device) == (gpu.vendor_id, gpu.device_id) && info.name == gpu.name
        })
        .expect("报告中的 DX12 设备");
    let supported = [wgpu::TextureFormat::Rgba8Unorm, mw_graphics::DEPTH]
        .into_iter()
        .all(|format| {
            adapter
                .get_texture_format_features(format)
                .flags
                .sample_count_supported(4)
        });
    assert_eq!(r.samples(), if supported { 4 } else { 1 });
}

#[test]
fn preference_keeps_an_available_gpu_and_reports_the_active_backend() {
    let Ok(r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    let auto = r.gpu_report().clone();
    drop(r);
    for preference in [BackendPreference::Vulkan, BackendPreference::Dx12] {
        let mut r = Renderer::offscreen_with_preference(SIZE, false, preference)
            .expect("自动模式能打开时，首选后端不可用也应能回退");
        let gpu = r.gpu_report();
        eprintln!(
            "{preference:?} → {} {} ×{}",
            gpu.backend,
            gpu.name,
            r.samples()
        );
        if auto.device_type != "cpu" {
            assert_ne!(gpu.device_type, "cpu");
        }
        if !cfg!(windows) || preference == BackendPreference::Vulkan {
            assert_eq!(gpu.backend, auto.backend);
        } else {
            assert!(matches!(gpu.backend.as_str(), "vulkan" | "dx12"));
        }
        if gpu.backend == "dx12" {
            #[cfg(windows)]
            check_dx12_samples(&r);
            // DX12 不支持通用时域超分。回退到普通放大时不能换后端或偷偷启用自研。
            r.set_quality(Quality {
                scale: 0.5,
                temporal: true,
                ..Default::default()
            });
            draw(&mut r);
            assert_eq!(r.gpu_report().backend, "dx12");
            assert_eq!(r.render_size().0, [160, 128]);
            assert!(r.render_size().1.is_some());
            assert_eq!(r.upscale_method(), None);
        } else {
            draw(&mut r);
        }
    }
}

#[test]
fn compatibility_takes_priority_over_vulkan() {
    let Ok(mut r) = Renderer::offscreen_with_preference(SIZE, true, BackendPreference::Vulkan)
    else {
        return;
    };
    if cfg!(windows) {
        assert_eq!(r.gpu_report().backend, "dx12");
    }
    assert_eq!(r.samples(), 1);
    draw(&mut r);
}
