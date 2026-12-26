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
    let required = std::env::var_os("MW_REQUIRE_DX12_UPSCALE").is_some();
    let Ok(r) = Renderer::offscreen(SIZE, false) else {
        assert!(!required, "要求实测 DX12，但没有可用设备");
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
        if required && preference == BackendPreference::Dx12 {
            assert_eq!(gpu.backend, "dx12");
        }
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
            // 同一设备上开启时域超分应改用单采样。能力不足时保留比例和失败原因。
            r.set_quality(Quality {
                scale: 0.5,
                temporal: true,
                ..Default::default()
            });
            draw(&mut r);
            assert_eq!(r.gpu_report().backend, "dx12");
            assert_eq!(r.render_size().0, [160, 128]);
            if let Some(why) = r.render_size().1 {
                eprintln!("DX12 通用超分不可用：{why}");
                assert_eq!(r.upscale_method(), None);
                assert!(!why.contains("当前图形后端不支持超分"));
                assert!(!required, "{why}");
                continue;
            }
            assert_eq!(
                r.upscale_method(),
                Some(mw_graphics::UpscaleMethod::General)
            );
            assert_eq!(r.samples(), 1);
            for (scale, sharpness) in [(0.5, 0.), (0.67, 0.3), (1., 1.), (0.5, 0.3)] {
                r.set_quality(Quality {
                    scale,
                    sharpness,
                    temporal: true,
                    ..Default::default()
                });
                for _ in 0..2 {
                    draw(&mut r);
                    let size = SIZE.map(|n| (n as f32 * scale).round() as u32);
                    assert_eq!(r.render_size(), (size, None));
                    assert_eq!(
                        r.upscale_method(),
                        Some(mw_graphics::UpscaleMethod::General)
                    );
                }
            }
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

/// 无外置库时验证正常退路，配置实验环境后同时覆盖实际管线和重建历史。
#[cfg(windows)]
#[test]
fn optional_temporal_methods_keep_the_scale_and_reveal_fallback() {
    use mw_graphics::UpscaleMethod::{General, Nss, XessSr};
    // 35% 下两边也要超过时域管线的 128 像素门槛，才能实际测试比例被拒绝。
    let size = [640, 480];
    let require = std::env::var_os("MW_REQUIRE_EXPERIMENTAL_SR").is_some();
    let Ok(control) = Renderer::offscreen(size, false) else {
        assert!(!require, "需要可用的图形设备");
        return;
    };
    let backend = control.gpu_report().backend.clone();
    drop(control);
    for method in [XessSr, Nss] {
        let mut r = Renderer::offscreen_with_method(size, false, method).unwrap();
        assert_eq!(r.gpu_report().backend, backend);
        if require && method == Nss {
            // 比例过低会被神经采样拒绝，这一帧先拉伸，下一帧改用通用超分。
            r.set_quality(Quality {
                method,
                scale: 0.35,
                temporal: true,
                ..Default::default()
            });
            draw(&mut r);
            assert!(r
                .upscale_refused()
                .is_some_and(|reason| reason.contains("50%")));
            draw(&mut r);
            assert_eq!(r.render_size(), ([224, 168], None));
            assert_eq!(r.upscale_method(), Some(General));
            r.set_quality(Quality {
                method,
                scale: 0.67,
                temporal: true,
                ..Default::default()
            });
            draw(&mut r);
            draw(&mut r);
            assert_eq!(r.upscale_method(), Some(Nss));
            assert_eq!(r.upscale_refused(), None);
        }
        for scale in [0.5, 0.67, 0.5] {
            r.set_quality(Quality {
                method,
                scale,
                temporal: true,
                ..Default::default()
            });
            for _ in 0..2 {
                draw(&mut r);
                assert_eq!(
                    r.render_size().0,
                    size.map(|v| (v as f32 * scale).round() as u32)
                );
                match r.upscale_method() {
                    Some(used) if used == method => {
                        assert_eq!(r.upscale_refused(), None);
                        assert_eq!(r.samples(), 1);
                    }
                    actual => {
                        assert!(
                            !require,
                            "{method:?} 回退到 {actual:?}，{:?}",
                            r.upscale_refused()
                        );
                        assert!(r.upscale_refused().is_some());
                        assert!(actual == Some(General) || r.render_size().1.is_some());
                    }
                }
            }
        }
    }
}

/// 兼容模式即使缺库也应直接报告后端不符，不尝试加载其他后端的运行库。
#[cfg(windows)]
#[test]
fn compatibility_rejects_optional_methods_before_loading_their_libraries() {
    use mw_graphics::UpscaleMethod::{Nss, XessSr};
    if Renderer::offscreen(SIZE, true).is_err() {
        return;
    }
    for method in [XessSr, Nss] {
        let r = Renderer::offscreen_with_method(SIZE, true, method).unwrap();
        assert_eq!(r.gpu_report().backend, "dx12");
        assert!(r
            .upscale_refused()
            .is_some_and(|reason| reason.contains("Vulkan")));
    }
}
