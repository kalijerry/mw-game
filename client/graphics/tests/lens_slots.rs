//! 镜头的中性默认值、停用原因，以及三个注册位置各装各的。需要设备的部分没有时跳过。
use glam::{Mat4, Vec3};
use mw_graphics::caps::{samples, Channel, Channels, Reason};
use mw_graphics::effect::FrameInputs;
use mw_graphics::lens::{lens_report, LensGpu, LensInputs, LensPass, LensRack, LensReport};
use mw_graphics::lens::{LensSettings, SkySource, Slot};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::{DepthBlur, Renderer};
use std::cell::RefCell;
use std::rc::Rc;
use wgpu::*;

const KEYS: [&str; 22] = [
    "exposure_compensation",
    "glow_strength",
    "depth_of_field",
    "focus_distance",
    "blur_amount",
    "vignette",
    "lens_quality",
    "camera_exposure",
    "camera_metering",
    "camera_nd_filter",
    "camera_cpl_filter",
    "look_style",
    "flare",
    "ghosts",
    "light_spots",
    "starburst",
    "halo",
    "dirt",
    "haze_glare",
    "point_spread",
    "optical_lens_preset",
    "optical_warp",
];

fn find(all: &[LensReport], key: &str) -> LensReport {
    *all.iter().find(|r| r.key == key).unwrap()
}

#[test]
fn neutral_settings_ask_for_nothing() {
    let all = lens_report(
        &LensSettings::default(),
        Channels::ALL,
        Channels::ALL,
        |_| true,
    );
    assert_eq!(all.iter().map(|r| r.key).collect::<Vec<_>>(), KEYS);
    assert!(all.iter().all(|r| !r.requested && !r.effective));
}

#[test]
fn exposure_and_depth_of_field_say_what_they_miss() {
    let mut settings = LensSettings::default();
    settings.basic.exposure = 1.;
    settings.basic.depth_of_field = DepthBlur::Photo;
    let report = |pack| lens_report(&settings, pack, Channels::ALL, |_| true);

    let all = report(samples::external_display_only().pack.channels);
    for key in ["exposure_compensation", "depth_of_field", "flare"] {
        assert_eq!(find(&all, key).reason, Some(Reason::ToneMapped));
    }
    assert!(find(&all, "depth_of_field").requested);
    assert!(!find(&all, "depth_of_field").effective);

    // 只缺深度时，只停用要深度的。
    let all = report(Channels::of(&[Channel::LinearColor]));
    let lacks = Some(Reason::Pack(Channel::Depth));
    assert_eq!(find(&all, "depth_of_field").reason, lacks);
    assert_ne!(find(&all, "exposure_compensation").reason, lacks);

    let all = report(samples::external_linear_and_depth().pack.channels);
    assert_ne!(find(&all, "depth_of_field").reason, lacks);
}

#[test]
fn the_sun_projects_to_the_middle_and_not_from_behind() {
    let view = Mat4::perspective_rh(1., 1., 0.1, 100.);
    let at = SkySource::project(view, Vec3::NEG_Z).unwrap();
    assert!((at[0] - 0.5).abs() < 1e-5 && (at[1] - 0.5).abs() < 1e-5);
    let up = SkySource::project(view, Vec3::new(0., 0.2, -1.)).unwrap();
    assert!(up[1] < 0.5, "往上是变小");
    assert_eq!(SkySource::project(view, Vec3::Z), None);
}

/// 记下被叫到时看见了什么，交出一张贴图。
struct Mark {
    slot: Slot,
    needs: Channels,
    view: TextureView,
    calls: Rc<RefCell<Vec<(Slot, bool, bool)>>>,
}

impl LensPass for Mark {
    fn needs(&self) -> Channels {
        self.needs
    }

    fn record(&mut self, _: &mut LensGpu<'_>, i: &LensInputs<'_>) -> Option<TextureView> {
        let seen = (self.slot, i.visibility.is_some(), i.highlights.is_some());
        self.calls.borrow_mut().push(seen);
        Some(self.view.clone())
    }
}

#[test]
fn empty_slots_are_skipped_and_the_rest_still_run() {
    let instance = Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()));
    let Ok(adapter) = adapter else {
        return eprintln!("跳过：没有离屏设备");
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let texture = device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d::default(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba16Float,
        usage: TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mark = |slot, needs: &[Channel]| {
        Box::new(Mark {
            slot,
            needs: Channels::of(needs),
            view: view.clone(),
            calls: calls.clone(),
        })
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut run = |rack: &mut LensRack, flare: f32| {
        let mut settings = LensSettings::default();
        settings.optics.flare = flare;
        let sky = SkySource {
            at: None,
            radius: 0.,
            color: [0.; 3],
        };
        let inputs = LensInputs {
            frame: FrameInputs {
                format: TextureFormat::Rgba16Float,
                linear: true,
                samples: 1,
                size: [1, 1],
                eye_proj: Mat4::IDENTITY,
                eye: Vec3::ZERO,
                origin: [0; 2],
                sun: Vec3::Y,
                daylight: 1.,
                plain: None,
            },
            delta_ms: 16.,
            settings,
            color: Some(&view),
            depth: None,
            exposure: None,
            sky: [sky; 2],
            visibility: None,
            highlights: None,
        };
        let mut gpu = LensGpu {
            device: &device,
            queue: &queue,
            encoder: &mut encoder,
        };
        rack.run(&mut gpu, inputs)
    };

    let mut rack = LensRack::default();
    let out = run(&mut rack, 1.);
    assert!(out.light.is_none());
    assert_eq!(out.skipped, [Some(Reason::NotInstalled); 3]);

    rack.install(Slot::Visibility, mark(Slot::Visibility, &[Channel::Depth]));
    rack.install(Slot::Highlights, mark(Slot::Highlights, &[]));
    rack.install(Slot::Optics, mark(Slot::Optics, &[Channel::LinearColor]));
    assert!(run(&mut rack, 0.).light.is_none());
    assert!(calls.borrow().is_empty(), "都关着时一个也不跑");

    let out = run(&mut rack, 1.);
    assert!(out.light.is_some());
    let lacks = Some(Reason::Pack(Channel::Depth));
    assert_eq!(out.skipped, [lacks, None, None]);
    let want = [
        (Slot::Highlights, false, false),
        (Slot::Optics, false, true),
    ];
    assert_eq!(*calls.borrow(), want);

    rack.remove(Slot::Highlights);
    assert!(run(&mut rack, 1.).light.is_some(), "撤掉一个不影响别的");
}

#[test]
fn changing_the_lens_leaves_quality_alone() {
    let mut r = match Renderer::offscreen([64, 48], false) {
        Ok(r) => r,
        Err(e) => return eprintln!("跳过：{e}"),
    };
    let before = r.quality_report();
    let mut settings = LensSettings::default();
    settings.basic.vignette = 0.5;
    r.set_lens_settings(settings);
    assert_eq!(r.lens_settings(), settings);
    assert_eq!(r.quality_report(), before);
}

/// 没打开过也报告能用，界面才不会把开关停用；打开后画一帧不报错。
#[test]
fn optics_are_available_before_and_after_the_first_switch_on() {
    let mut r = match Renderer::offscreen([64, 48], false) {
        Ok(r) => r,
        Err(e) => return eprintln!("跳过：{e}"),
    };
    let tiles = TileSet::placeholder(1);
    r.enable_voxels(&tiles, &ShaderPack::builtin_top()).unwrap();
    if r.quality_report().device_why.is_some() {
        return eprintln!("跳过：显卡只有基础画面");
    }
    let flare = |r: &Renderer| {
        let report = r.lens_report();
        *report.iter().find(|i| i.key == "flare").unwrap()
    };
    assert_eq!((flare(&r).effective, flare(&r).reason), (false, None));
    let mut settings = LensSettings::default();
    settings.optics.flare = 1.;
    r.set_lens_settings(settings);
    assert_eq!(r.lens_settings(), settings);
    assert_eq!((flare(&r).effective, flare(&r).reason), (true, None));
}
