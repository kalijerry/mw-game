use super::pack::*;

#[test]
fn builtin_declares_every_entry_point() {
    assert!(has_entry_points(BUILTIN, Tier::Baseline));
    assert!(has_entry_points(BUILTIN_LOW, Tier::Low));
    assert!(has_entry_points(BUILTIN_HIGH, Tier::High));
    assert!(
        !has_entry_points(BUILTIN, Tier::High),
        "no shadow pass entry"
    );
    assert!(!has_entry_points("fn vs() {}", Tier::Baseline));
}

#[test]
fn missing_or_broken_directory_falls_back() {
    let dir = std::env::temp_dir().join(format!("mw-pack-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = ShaderPack::load(Some(&dir), Tier::High);
    assert_eq!((p.tier, p.origin.as_str()), (Tier::High, "内置高档"));
    std::fs::write(dir.join("voxel.wgsl"), "// no entry points").unwrap();
    assert_eq!(
        ShaderPack::load(Some(&dir), Tier::Baseline).origin,
        "内置基础档"
    );
}

#[test]
fn high_tier_is_used_only_when_requested_and_present() {
    let dir = std::env::temp_dir().join(format!("mw-pack-hi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("voxel.wgsl"), BUILTIN).unwrap();
    std::fs::write(
        dir.join("voxel_high.wgsl"),
        format!("// high\n{BUILTIN_HIGH}"),
    )
    .unwrap();
    assert_eq!(
        ShaderPack::load(Some(&dir), Tier::Baseline).tier,
        Tier::Baseline
    );
    let hi = ShaderPack::load(Some(&dir), Tier::High);
    assert_eq!(hi.tier, Tier::High);
    assert!(hi.source.starts_with("// high"));
    assert_eq!(hi.caps(), Caps::default(), "自带的高档着色器不走内置通道");
    assert_eq!(ShaderPack::builtin_high().caps(), Caps::LAYERED);
    let medium = ShaderPack::load(Some(&dir), Tier::Medium);
    assert!(medium.is_builtin() && medium.caps() == ShaderPack::builtin_medium().caps());
    std::fs::write(dir.join("voxel_low.wgsl"), BUILTIN_LOW).unwrap();
    let custom_low = ShaderPack::load(Some(&dir), Tier::Low);
    assert_eq!(custom_low.caps(), Caps::default());
}

/// 取样次数表改名、漏项时着色器编译不过；这里防的是低一档的某一项反而比上一档多。
#[test]
fn a_lower_tier_never_samples_more_than_the_next() {
    let table = |text: &'static str| -> Vec<(&str, f32)> {
        let rows = text.lines().filter_map(|l| l.strip_prefix("const "));
        rows.map(|row| {
            let (name, rest) = row.split_once(" = ").expect("名字 = 数值");
            let number = rest.split(';').next().unwrap_or_default();
            (name, number.parse().expect("数值"))
        })
        .collect()
    };
    let top = table(include_str!("shaders/top/steps_top.wgsl"));
    let high = table(include_str!("shaders/top/steps_high.wgsl"));
    assert_eq!(top.len(), high.len());
    for ((name, most), (same, count)) in top.iter().zip(&high) {
        assert_eq!(name, same, "两张表顺序一致，便于对照");
        // 前者是步子的倍数，步数少的档位要更大才看得一样远；后者补的是没有光追时缺的光。
        if !["CLOUD_SUN_GROW", "GROUND_GLOW"].contains(name) {
            assert!(count <= most, "{name}");
        }
    }
    // 有光追的两档关掉全局光照后画面不能变。
    for tier in [&top, &high] {
        assert!(tier.contains(&("GROUND_GLOW", 0.)));
    }
    // 步数少的档位，云的起点逐帧错开会一跳一跳的，站着不动也看得见。
    assert!(high.contains(&("CLOUD_DRIFT", 0.)));
}

/// 轻量画法的两张表：阴影取样次数低档不多于标准档，低档不画星星。
#[test]
fn the_low_tier_never_samples_more_than_medium() {
    let low = include_str!("shaders/lite/steps_low.wgsl");
    let medium = include_str!("shaders/lite/steps_medium.wgsl");
    let taps = |text: &str| -> u32 {
        let (_, rest) = text
            .split_once("LITE_SHADOW_TAPS: i32 = ")
            .expect("取样次数");
        rest.split(';').next().unwrap().parse().expect("数值")
    };
    assert!(taps(low) <= taps(medium));
    assert!(low.contains("LITE_STARS: bool = false;"));
    assert!(medium.contains("LITE_STARS: bool = true;"));
}

#[test]
fn lite_packs_are_valid_forward_shaders() {
    for tier in [Tier::Low, Tier::Medium] {
        let pack = ShaderPack::builtin_for(tier);
        assert!(has_entry_points(&pack.source, tier));
        crate::shader_check::validate(&pack.source).unwrap();
        assert!(pack.source.contains("fn rims("));
        assert!(
            !pack.source.contains("fn solid_fs("),
            "轻量画法不写几何贴图"
        );
    }
}

#[test]
fn each_tier_has_its_own_capabilities() {
    let caps = |tier| ShaderPack::builtin_for(tier).caps();
    assert_eq!(caps(Tier::Baseline), Caps::default());
    for tier in [Tier::Low, Tier::Medium] {
        let c = caps(tier);
        assert!(c.linear && c.cloud_sheet && c.single && !c.deferred && !c.fast_raster);
        assert_eq!(c.far_shadow, tier == Tier::Medium);
        assert!(tier.lit() && !tier.layered());
    }
    for tier in [Tier::High, Tier::Top] {
        let c = caps(tier);
        assert!(c.deferred && c.single && tier.layered() && tier.lit());
    }
    assert!(!Tier::Baseline.lit());
}

/// 分层两档的源码仍带着顶点受光和天空那几个函数。
#[test]
fn layered_packs_keep_the_vertex_light_functions() {
    for source in [BUILTIN_HIGH, BUILTIN_TOP] {
        for name in ["direct_sun", "lamp_colour", "ambient_light", "sky_vs"] {
            assert_eq!(source.matches(&format!("fn {name}(")).count(), 1, "{name}");
        }
    }
}

#[test]
fn fast_raster_has_its_own_forward_sampling_path() {
    let fast = ShaderPack::fast_raster();
    assert!(fast.is_builtin() && fast.caps().fast_raster);
    assert_eq!(fast.tier, Tier::Baseline);
    assert!(!fast.caps().deferred && !fast.caps().linear);
    assert!(has_entry_points(&fast.source, fast.tier));
    assert!(!fast.source.contains("smooth_sampler"));
    assert!(!ShaderPack::builtin().caps().fast_raster);
    assert!(BUILTIN.contains("smooth_sampler"));
}
