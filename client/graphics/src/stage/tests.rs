//! 画质切换的状态变化。需要设备的部分在没有显卡的机器上自动跳过。
use super::*;
use crate::device::Screen;
use crate::pipeline::Passes;
use crate::upscale::{self, Source};
use std::time::Duration;

const ON: Quality = Quality {
    scale: 0.5,
    temporal: true,
    sharpness: 0.3,
    method: Method::General,
};

#[test]
fn quality_is_clamped() {
    let c = Quality {
        scale: 0.1,
        temporal: true,
        sharpness: f32::NAN,
        ..Default::default()
    }
    .clamped();
    assert_eq!((c.scale, c.sharpness), (Quality::MIN_SCALE, 0.));
    assert_eq!(Quality::default().clamped(), Quality::default());
}

fn advance(stage: &mut Stage, s: &Screen, p: &Passes, source: &Source) {
    let recipe = || Recipe {
        passes: p.layouts.clone(),
        voxels: None,
    };
    stage.advance(&s.device, &s.queue, source, recipe, false);
}

/// 和渲染器一样分两步换贴图，不等停手。
fn fit(stage: &mut Stage, s: &Screen, size: [u32; 2]) -> bool {
    stage.outgrown(&s.device, &s.queue, size, true);
    stage.fit(&s.device, &s.queue, size)
}

/// 编译在后台进行：等待期间每帧都能用普通放大出画面，编好后自动换上。
#[test]
fn building_never_blocks_and_then_switches() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, crate::UpscaleMethod::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts, false);
    stage.set_quality(ON);
    if upscale::missing(&s.device, &s.upscalers, Method::General).is_some() {
        return;
    }
    advance(&mut stage, &s, &p, &s.upscalers);
    assert!(!fit(&mut stage, &s, size), "还没编好");
    assert_eq!(stage.targets.render, [256, 256], "先用普通放大");
    let start = Instant::now();
    while !matches!(stage.temporal, Temporal::Ready(_)) {
        assert_eq!(stage.problem(), None);
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(5));
        advance(&mut stage, &s, &p, &s.upscalers);
    }
    assert!(fit(&mut stage, &s, size));
    assert!(!fit(&mut stage, &s, [64, 64]), "窗口太小时不用");
    assert!(fit(&mut stage, &s, size));
    stage.fail("通用录制失败".into());
    assert_eq!(stage.method(), None, "旧贴图还在也不算启用");
    assert_eq!(stage.problem(), Some("通用录制失败"));
    assert_eq!(stage.refused(), None);
    advance(&mut stage, &s, &p, &s.upscalers);
    assert!(!fit(&mut stage, &s, size));
    stage.set_quality(Quality::default());
    assert!(!fit(&mut stage, &s, size));
    assert!(stage.targets.scene.is_none(), "原生比例直接画到窗口");
}

/// 不需要图形设备即可核对算法分派，实验路径只在显式指定时使用。
#[test]
fn a_missing_vendor_library_requests_general_even_on_an_unsupported_backend() {
    let source = Source::general(Backend::Dx12);
    for method in [Method::General, Method::XessSr] {
        assert_eq!(source.method(method), Method::General);
    }
    for method in [Method::Own, Method::Ai] {
        assert_eq!(source.method(method), method);
    }
}

#[test]
fn an_unsupported_backend_scales_plainly_and_says_why() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, crate::UpscaleMethod::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts, false);
    for backend in [Backend::Gl, Backend::Dx12] {
        let source = Source::general(backend);
        let why = source.general_missing(&s.device).unwrap();
        for method in [Method::General, Method::XessSr] {
            stage.set_quality(Quality { method, ..ON });
            assert_eq!(upscale::missing(&s.device, &source, method), Some(why));
            let made = upscale::create(&s.device, &s.queue, &source, method, true);
            assert_eq!(made.err().as_deref(), Some(why));
            advance(&mut stage, &s, &p, &source);
            assert_eq!(stage.problem(), Some(why));
            assert!(!fit(&mut stage, &s, size));
            assert_eq!(stage.targets.render, [256, 256], "保留手动比例");
            assert_eq!(stage.method(), None);
            assert!(stage.guides().is_none());
            assert!(stage.kit().is_none());
        }
    }
}

/// 通用管线创建失败后，自动比例恢复为原生时也不能反复启动编译线程。
#[test]
fn a_failed_general_build_stays_plain_until_reenabled() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, Method::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts, false);
    for method in [Method::General, Method::XessSr] {
        let request = Quality { method, ..ON };
        stage.set_quality(request);
        let (send, job) = std::sync::mpsc::channel();
        stage.temporal = Temporal::Building {
            job,
            started: Instant::now(),
            method: Method::General,
        };
        assert!(send.send(Err("通用管线创建失败".into())).is_ok());
        for scale in [0.5, 1., 1.] {
            stage.set_quality(Quality { scale, ..request });
            stage.advance(
                &s.device,
                &s.queue,
                &s.upscalers,
                || panic!("重复编译"),
                true,
            );
            assert_eq!(stage.problem(), Some("通用管线创建失败"));
            assert_eq!(stage.refused(), None);
            assert!(!fit(&mut stage, &s, size));
            assert_eq!(stage.targets.render, crate::targets::scaled(size, scale));
            assert_eq!(stage.method(), None);
        }
        stage.set_quality(Quality::default());
        stage.set_quality(request);
        assert!(matches!(stage.temporal, Temporal::Off));
        assert_eq!(stage.problem(), None);
    }
}

/// 离屏采样仍能显式选择自研算法，窗口尺寸不变时也能切换。
#[test]
fn explicit_own_can_be_switched_to() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, crate::UpscaleMethod::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts, false);
    let mut run = |method, source: &Source| {
        stage.set_quality(Quality { method, ..ON });
        let recipe = || Recipe {
            passes: p.layouts.clone(),
            voxels: None,
        };
        stage.advance(&s.device, &s.queue, source, recipe, true);
        assert_eq!(stage.problem(), None);
        assert!(fit(&mut stage, &s, size));
        stage.method()
    };
    let other = Source::general(Backend::Dx12);
    assert_eq!(run(Method::Own, &other), Some(Method::Own));
    if s.upscalers.general_missing(&s.device).is_none() {
        assert_eq!(run(Method::General, &s.upscalers), Some(Method::General));
        assert_eq!(run(Method::Own, &s.upscalers), Some(Method::Own));
    }
}

/// 无需真的等待 45 秒，分别覆盖窗口轮询和离屏等待。
#[test]
fn ai_timeout_falls_back_and_does_not_stick_to_the_next_selection() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, Method::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts, false);
    let recipe = || Recipe {
        passes: p.layouts.clone(),
        voxels: None,
    };
    for wait in [false, true] {
        stage.set_quality(Quality {
            method: Method::Ai,
            ..ON
        });
        let (_send, job) = std::sync::mpsc::channel();
        stage.temporal = Temporal::Building {
            job,
            started: Instant::now() - Duration::from_secs(60),
            method: Method::Ai,
        };
        stage.advance(&s.device, &s.queue, &s.upscalers, recipe, wait);
        assert_eq!(stage.refused(), Some("实验超分准备超时"));
        assert_eq!(stage.method(), None);
        stage.advance(&s.device, &s.queue, &s.upscalers, recipe, true);
        if let Some(why) = s.upscalers.general_missing(&s.device) {
            assert_eq!(stage.problem(), Some(why));
        } else {
            assert!(fit(&mut stage, &s, size));
            assert_eq!(stage.method(), Some(Method::General));
            assert_eq!(stage.problem(), None);
            stage.fail("通用也不可用".into());
            assert_eq!(stage.problem(), Some("通用也不可用"));
        }
        assert!(!fit(&mut stage, &s, size));
        stage.set_quality(Quality::default());
        assert_eq!(stage.refused(), None);
        assert_eq!(stage.problem(), None);
    }
}
