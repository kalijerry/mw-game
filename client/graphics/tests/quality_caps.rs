//! 各项画质的预设、单项覆盖和用不了的原因。前几条不需要显卡，最后一条没有离屏设备时跳过。
use glam::DVec3;
use mw_graphics::caps::{resolve, samples, Channel, Channels, DeviceSupply, Item, Level};
use mw_graphics::caps::{PackSupply, Reason, Request};
use mw_graphics::voxel::lighting::LocalLight;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;

const TIERS: [Tier; 6] = [
    Tier::Baseline,
    Tier::Low,
    Tier::Medium,
    Tier::High,
    Tier::Top,
    Tier::Cinema,
];

/// 照决策单独写出的预设，每列一档。
const PRESETS: [(&str, [&str; 6]); 10] = [
    ("shadows", ["off", "low", "medium", "high", "top", "cinema"]),
    (
        "clouds_fog",
        ["off", "low", "medium", "high", "top", "cinema"],
    ),
    ("water", ["off", "low", "medium", "high", "top", "cinema"]),
    (
        "material_detail",
        ["off", "low", "medium", "high", "top", "cinema"],
    ),
    ("voxel_range", ["off", "off", "off", "off", "off", "cinema"]),
    (
        "voxel_reflection",
        ["off", "off", "off", "high", "top", "cinema"],
    ),
    (
        "lamp_shadows",
        ["off", "off", "off", "high", "top", "cinema"],
    ),
    (
        "indirect_light",
        ["off", "off", "off", "high", "top", "cinema"],
    ),
    ("hand_light", ["off", "off", "off", "off", "top", "top"]),
    ("actor_shadows", ["off", "off", "off", "off", "top", "top"]),
];

#[test]
fn presets_match_the_agreed_table() {
    for (k, tier) in TIERS.into_iter().enumerate() {
        let want: String = PRESETS
            .iter()
            .map(|(key, row)| format!("{key} {}\n", row[k]))
            .collect();
        assert_eq!(samples::table(tier), want, "{tier:?}");
    }
    for item in Item::ALL {
        assert_eq!(Item::from_key(item.key()), Some(item));
    }
    assert_eq!(Item::from_key("later"), None);
    assert_eq!(Level::from_key("later"), None);
}

#[test]
fn presets_agree_with_what_the_tiers_already_do() {
    for tier in TIERS {
        let (request, detail) = (Request::preset(tier), tier.detail());
        let on = |item| request.level(item).on();
        assert_eq!(on(Item::Shadows), tier.shadow_map().is_some());
        // 轻量画法预设里要了材质细节，但它给不出。
        let pack = PackSupply::of(&ShaderPack::builtin_for(tier));
        assert_eq!(pack.level(Item::MaterialDetail).on(), tier.layered());
        if tier.layered() {
            // 基础档的细致程度没人读，它不走分层画法。
            assert_eq!(on(Item::VoxelReflection), detail.tracing.steps > 0);
            assert_eq!(on(Item::LampShadows), detail.tracing.lamps > 0);
        }
    }
}

#[test]
fn a_tier_without_changes_gets_all_it_asks_for() {
    for tier in TIERS {
        let pack = PackSupply::of(&ShaderPack::builtin_for(tier));
        assert_eq!(pack.problems(), Vec::<String>::new());
        let request = Request::preset(tier);
        let report = resolve(&request, &pack, &DeviceSupply::FULL);
        for r in report.items() {
            if r.item == Item::MaterialDetail && tier.lit() && !tier.layered() {
                let why = Some(Reason::Most(Level::Off));
                assert_eq!((r.effective, r.reason), (Level::Off, why), "{tier:?}");
                continue;
            }
            let got = (r.effective, r.reason);
            assert_eq!(got, (request.level(r.item), None), "{tier:?} {:?}", r.item);
        }
    }
}

#[test]
fn hand_light_can_be_switched_on_any_layered_tier_and_off_at_the_top() {
    let ask = |tier, level| {
        let request = Request::preset(tier).with(Item::HandLight, level);
        let pack = PackSupply::of(&ShaderPack::builtin_for(tier));
        let r = *resolve(&request, &pack, &DeviceSupply::FULL).get(Item::HandLight);
        (r.effective.on(), r.reason)
    };
    for tier in [Tier::High, Tier::Top, Tier::Cinema] {
        assert_eq!(ask(tier, Level::Top), (true, None), "{tier:?}");
        assert_eq!(ask(tier, Level::Off), (false, None), "{tier:?}");
    }
    // 基础画面和轻量画法没有动态灯清单，手里的光走手灯。
    let lacks = Some(Reason::Pack(Channel::LocalLights));
    for tier in [Tier::Baseline, Tier::Low, Tier::Medium] {
        assert_eq!(ask(tier, Level::Top), (false, lacks), "{tier:?}");
    }
}

#[test]
fn changing_one_item_leaves_the_others_alone() {
    for sample in samples::all() {
        let before = sample.report();
        for item in Item::ALL {
            for level in Level::ALL {
                let mut changed = sample.clone();
                changed.request = sample.request.with(item, level);
                let after = changed.report();
                assert_eq!(after.get(item).requested, level);
                for other in Item::ALL.into_iter().filter(|o| *o != item) {
                    assert_eq!(after.get(other), before.get(other), "{}", sample.name);
                }
                changed.request = changed.request.without(item);
                assert_eq!(changed.report(), before);
            }
        }
    }
}

#[test]
fn an_adjustable_pack_goes_down_freely_and_up_to_its_limit() {
    let mut sample = samples::external_linear_and_depth();
    let mut water = |level| {
        sample.request = sample.request.with(Item::Water, level);
        let r = *sample.report().get(Item::Water);
        (r.effective, r.reason)
    };
    assert_eq!(water(Level::Off), (Level::Off, None));
    assert_eq!(water(Level::Low), (Level::Low, None));
    let most = Some(Reason::Most(Level::Medium));
    assert_eq!(water(Level::Top), (Level::Medium, most));
}

#[test]
fn missing_channels_and_bad_claims_are_explained() {
    // 不追踪光线的画法停在关，不会因为玩家要了就说开着。
    let mut plain = samples::lite(Tier::Medium);
    plain.request = plain.request.with(Item::VoxelReflection, Level::High);
    let r = *plain.report().get(Item::VoxelReflection);
    let off = Some(Reason::Pack(Channel::Geometry));
    assert_eq!((r.effective, r.reason), (Level::Off, off));

    let outside = samples::external_linear_and_depth().report();
    let r = outside.get(Item::VoxelReflection);
    assert_eq!(r.reason, Some(Reason::Pack(Channel::Geometry)));

    let mut weak = samples::layered_with_rays();
    weak.device = DeviceSupply {
        channels: Channels::ALL.without(Channel::VoxelGrid),
        why: Some("驱动的原话".into()),
    };
    let report = weak.report();
    assert_eq!(report.device_why.as_deref(), Some("驱动的原话"));
    for item in [
        Item::VoxelReflection,
        Item::LampShadows,
        Item::IndirectLight,
    ] {
        let r = report.get(item);
        assert_eq!((r.pack, r.effective), (Level::Cinema, Level::Off));
        assert_eq!(r.device_lacks, Some(Channel::VoxelGrid));
        assert_eq!(r.reason, Some(Reason::Device(Channel::VoxelGrid)));
        assert!(!r.reason.unwrap().to_string().is_empty());
    }
    assert_eq!(report.get(Item::Shadows).effective, Level::Top);

    let claim = [(Item::VoxelReflection, Level::Top)];
    let bad = PackSupply::external("乱写的", Channels::of(&[Channel::Geometry]), &claim);
    assert_eq!(bad.problems().len(), 2);
    let report = resolve(&Request::preset(Tier::Top), &bad, &DeviceSupply::FULL);
    assert_eq!(report.get(Item::VoxelReflection).effective, Level::Off);
}

#[test]
fn a_channel_that_is_not_running_is_never_reported_as_used() {
    let report = samples::layered_with_rays().report();
    assert_eq!(report.get(Item::Shadows).used, None, "没有渲染器时不编造");
    let seen = report.observed(|item| item != Item::IndirectLight);
    let r = seen.get(Item::IndirectLight);
    assert_eq!((r.effective, r.used), (Level::Top, Some(Level::Off)));
    assert_eq!(r.reason, Some(Reason::NotRunning));
    assert_eq!(seen.get(Item::Shadows).used, Some(Level::Top));
}

#[test]
fn the_renderer_reports_what_is_really_installed() {
    let mut r = match Renderer::offscreen([64, 48], false) {
        Ok(r) => r,
        Err(e) => return eprintln!("跳过：{e}"),
    };
    let tiles = TileSet::placeholder(1);
    r.enable_voxels(&tiles, &ShaderPack::builtin_top()).unwrap();
    let report = r.quality_report();
    if report.device_why.is_some() {
        let layered = Item::ALL.iter().any(|i| report.get(*i).effective.on());
        assert!(!layered, "退回基础画面后不能还说开着");
        return;
    }
    assert_eq!(report.get(Item::Shadows).used, Some(Level::Top));
    // 没人送体素网格，也没装间接光通道，档位再高也不算在用。
    for item in [Item::VoxelReflection, Item::IndirectLight] {
        assert_eq!(report.get(item).used, Some(Level::Off));
        assert_eq!(report.get(item).reason, Some(Reason::NotRunning));
    }
    // 手持光源按这一帧有没有会动的灯或手持彩灯报告。
    let used = |r: &Renderer| r.quality_report().get(Item::HandLight).used;
    let lamp = || LocalLight::glow(1, DVec3::ZERO, [90, 190, 255], 15);
    assert_eq!(used(&r), Some(Level::Off));
    r.voxels().unwrap().0.set_moving_lights(&[lamp()]);
    assert_eq!(used(&r), Some(Level::Top));
    r.voxels().unwrap().0.set_moving_lights(&[]);
    assert_eq!(used(&r), Some(Level::Off));
    r.voxels().unwrap().0.set_held_lights([lamp()]);
    assert_eq!(used(&r), Some(Level::Top));
    // 反射和灯影各自要网格，谁开着就留着，最后一个关掉才撤。
    let off = Request::preset(Tier::Low);
    for item in [Item::VoxelReflection, Item::LampShadows] {
        r.set_quality_request(Some(off.with(item, Level::High)));
        assert!(r.grid_writer().is_some(), "{item:?}");
        assert_eq!(r.quality_report().get(item).used, Some(Level::High));
        r.set_quality_request(Some(off));
        assert!(r.grid_writer().is_none(), "{item:?}");
    }
    let own = Request::preset(Tier::Top).with(Item::Shadows, Level::Low);
    r.set_quality_request(Some(own));
    assert_eq!(r.quality_request(), own);
    // 只记账还没装上时，不能说已经在用。
    let shadows = |r: &Renderer| *r.quality_report().get(Item::Shadows);
    assert_eq!(shadows(&r).effective, Level::Low);
    assert_eq!(shadows(&r).reason, Some(Reason::NotRunning));
    assert_eq!(r.apply_scene_quality(), Ok(true));
    assert_eq!(shadows(&r).used, Some(Level::Low));
    assert_eq!(shadows(&r).reason, None);
    assert_eq!(r.apply_scene_quality(), Ok(false), "没有变化时不重编");
}
