use super::*;
use crate::shader_check::validate;

const LAYERED: [Tier; 2] = [Tier::High, Tier::Top];
const LITE: [Tier; 2] = [Tier::Low, Tier::Medium];

/// 每一档的阴影图、云图缩小倍数和倒影比例，照改动之前的数值另写一份。
const BEFORE: [(Tier, (u32, f32), u32, f32); 4] = [
    (Tier::Low, (1024, 48.), 5, 0.),
    (Tier::Medium, (2048, super::super::shadow::RADIUS), 4, 0.3),
    (Tier::High, (2048, super::super::shadow::RADIUS), 3, 0.4),
    (Tier::Top, (2048, super::super::shadow::RADIUS), 2, 0.6),
];

fn differing(a: &str, b: &str) -> Vec<String> {
    assert_eq!(a.lines().count(), b.lines().count());
    let rows = a.lines().zip(b.lines()).filter(|(x, y)| x != y);
    rows.map(|(x, _)| x.split(' ').nth(1).unwrap_or(x).to_owned())
        .collect()
}

#[test]
fn a_tier_without_changes_stays_byte_for_byte_the_same() {
    for (tier, shadow, shrink, planar) in BEFORE {
        let pack = ShaderPack::builtin_for(tier);
        let same = pack.fitted(&Request::preset(tier));
        assert_eq!(same.source, pack.source, "{tier:?}");
        assert_eq!(same.scene, Scene::preset(tier));
        assert_eq!(same.scene.shadow_map(), Some(shadow));
        let detail = same.scene.detail();
        assert_eq!(detail, tier.detail());
        assert_eq!((detail.cloud_shrink, detail.planar), (shrink, planar));
        assert_eq!(same.scene.hushed(Effects::ALL), Effects::ALL);
    }
    let basic = ShaderPack::builtin();
    let asked = Request::preset(Tier::Baseline).with(Item::Water, Level::Top);
    let same = basic.fitted(&asked);
    assert_eq!((same.source, same.scene), (basic.source, basic.scene));
    assert_eq!(basic.scene.hushed(Effects::ALL), Effects::ALL);
    assert_eq!(basic.scene.shadow_map(), None);
}

#[test]
fn one_item_only_touches_its_own_numbers_and_comes_back() {
    for tier in LAYERED {
        let pack = ShaderPack::builtin_for(tier);
        let plain = Request::preset(tier);
        for (at, item) in ITEMS.into_iter().enumerate() {
            for level in Level::ALL {
                let changed = pack.fitted(&plain.with(item, level));
                assert_eq!(changed.scene.level(item), Some(level));
                for name in differing(&pack.source, &changed.source) {
                    assert!(STEPS[at].contains(&name.as_str()), "{item:?} 改了 {name}");
                }
                for other in ITEMS.into_iter().filter(|o| *o != item) {
                    assert_eq!(changed.scene.level(other), pack.scene.level(other));
                }
                let (detail, own) = (changed.scene.detail(), pack.scene.detail());
                assert_eq!(detail.tracing, own.tracing);
                if item != Item::CloudsFog {
                    assert_eq!(detail.cloud_shrink, own.cloud_shrink);
                }
                if item != Item::Water {
                    assert_eq!(detail.planar, own.planar);
                }
                if item != Item::Shadows {
                    assert_eq!(changed.scene.shadow_map(), pack.scene.shadow_map());
                }
                assert_eq!(
                    changed.fitted(&plain).source,
                    pack.source,
                    "{item:?} 没还原"
                );
            }
        }
    }
}

#[test]
fn every_managed_number_is_in_every_table() {
    let layered = [Tier::Low, Tier::Medium, Tier::High, Tier::Top];
    for (tables, tiers, names) in [
        (true, &layered[..], STEPS.concat()),
        (false, &LITE[..], LITE_STEPS.concat()),
    ] {
        // 分层画法的低、中两张表只在高、最高档单项调低时用到。
        for tier in tiers {
            let pack = if tables && !tier.layered() {
                Tier::High
            } else {
                *tier
            };
            let source = ShaderPack::builtin_for(pack).source;
            for name in &names {
                let head = format!("const {name} = ");
                assert_eq!(source.matches(&head).count(), 1, "{tier:?} {name}");
                assert_eq!(steps(tables, *tier).matches(&head).count(), 1, "{name}");
            }
        }
    }
}

#[test]
fn raising_everything_on_high_matches_the_top_numbers() {
    let ask = |tier, level| {
        ITEMS
            .into_iter()
            .fold(Request::preset(tier), |r, i| r.with(i, level))
    };
    let raised = ShaderPack::builtin_high().fitted(&ask(Tier::High, Level::Top));
    let top = ShaderPack::builtin_top();
    for name in STEPS.concat() {
        let of = |s: &str| value(s, name).map(|at| s[at].to_owned());
        assert_eq!(of(&raised.source), of(&top.source), "{name}");
    }
    assert_eq!(raised.scene.detail().planar, 0.6);
    // 体素追踪不归这里管，仍是高档的。
    assert_eq!(raised.scene.detail().tracing, Tier::High.detail().tracing);
}

#[test]
fn switching_off_leaves_lamp_shadows_alone() {
    let ask = Request::preset(Tier::Top).with(Item::Shadows, Level::Off);
    let scene = ShaderPack::builtin_top().fitted(&ask).scene;
    assert!(!scene.casts_sun());
    assert_eq!(scene.shadow_map(), Some(NO_SHADOW));
    assert!(scene.hushed(Effects::ALL).has(Effects::SHADOW));
    let ask = Request::preset(Tier::Top).with(Item::Water, Level::Off);
    let scene = ShaderPack::builtin_top().fitted(&ask).scene;
    assert!(!scene.hushed(Effects::ALL).has(Effects::WATER));
    assert_eq!(scene.detail().planar, 0.);
}

#[test]
fn mixed_levels_still_compile() {
    for (tier, levels) in [
        (Tier::High, [Level::Off, Level::Top, Level::Low, Level::Top]),
        (Tier::High, [Level::Top, Level::Off, Level::Top, Level::Off]),
        (
            Tier::Top,
            [Level::Low, Level::Medium, Level::Off, Level::Low],
        ),
        (
            Tier::Top,
            [Level::Medium, Level::Low, Level::High, Level::Medium],
        ),
    ] {
        let zipped = ITEMS.into_iter().zip(levels);
        let ask = zipped.fold(Request::preset(tier), |r, (i, l)| r.with(i, l));
        let pack = ShaderPack::builtin_for(tier).fitted(&ask);
        validate(&pack.compiled(false)).unwrap();
    }
}

#[test]
fn one_item_on_lite_only_touches_its_own_numbers_and_comes_back() {
    for tier in LITE {
        let pack = ShaderPack::builtin_for(tier);
        let plain = Request::preset(tier);
        for (at, item) in ITEMS.into_iter().enumerate() {
            for level in Level::ALL {
                let changed = pack.fitted(&plain.with(item, level));
                let most = level.min(item.spec().lite);
                assert_eq!(changed.scene.level(item), Some(most), "{tier:?} {item:?}");
                for name in differing(&pack.source, &changed.source) {
                    assert!(
                        LITE_STEPS[at].contains(&name.as_str()),
                        "{item:?} 改了 {name}"
                    );
                }
                for other in ITEMS.into_iter().filter(|o| *o != item) {
                    assert_eq!(changed.scene.level(other), pack.scene.level(other));
                }
                if item != Item::Shadows {
                    assert_eq!(changed.scene.shadow_map(), pack.scene.shadow_map());
                }
                if item != Item::CloudsFog {
                    let detail = changed.scene.detail();
                    assert_eq!(detail.cloud_shrink, pack.scene.detail().cloud_shrink);
                }
                let back = changed.fitted(&plain);
                assert_eq!(back.source, pack.source, "{item:?} 没还原");
                assert_eq!(back.scene, pack.scene);
            }
        }
    }
}

#[test]
fn switching_off_on_lite_frees_what_the_item_holds() {
    for tier in LITE {
        let pack = ShaderPack::builtin_for(tier);
        let off = |item| {
            pack.fitted(&Request::preset(tier).with(item, Level::Off))
                .scene
        };
        let shadows = off(Item::Shadows);
        assert!(!shadows.casts_sun() && !shadows.far_shadow(pack.caps()));
        assert_eq!(shadows.shadow_map(), Some(NO_SHADOW));
        assert!(!off(Item::CloudsFog)
            .hushed(Effects::ALL)
            .has(Effects::CLOUDS));
        let water = off(Item::Water);
        assert!(!water.hushed(Effects::ALL).has(Effects::WATER) && !water.echoes());
        assert_eq!(pack.scene.hushed(Effects::ALL), Effects::ALL);
    }
}

#[test]
fn far_shadow_and_echoes_follow_the_level_not_the_tier() {
    for tier in LITE {
        let pack = ShaderPack::builtin_for(tier);
        for (level, on) in [(Level::Low, false), (Level::Medium, true)] {
            let ask = Request::preset(tier)
                .with(Item::Shadows, level)
                .with(Item::Water, level);
            let scene = pack.fitted(&ask).scene;
            assert_eq!(scene.far_shadow(pack.caps()), on, "{tier:?} {level:?}");
            assert_eq!(scene.echoes(), on, "{tier:?} {level:?}");
        }
    }
}

#[test]
fn every_lite_combination_compiles() {
    let levels = [Level::Off, Level::Low, Level::Medium];
    for tier in LITE {
        let pack = ShaderPack::builtin_for(tier);
        for n in 0..27 {
            let ask = Request::preset(tier)
                .with(Item::Shadows, levels[n % 3])
                .with(Item::CloudsFog, levels[n / 3 % 3])
                .with(Item::Water, levels[n / 9]);
            validate(&pack.fitted(&ask).compiled(false)).unwrap_or_else(|e| panic!("{n}: {e}"));
        }
    }
}

#[test]
fn lite_step_tables_share_names_and_only_rise() {
    let table = |tier| {
        steps(false, tier)
            .lines()
            .filter_map(|l| l.strip_prefix("const "))
            .map(|l| {
                let (name, rest) = l.split_once(" = ").unwrap();
                let number: f32 = rest.split(';').next().unwrap().parse().unwrap();
                (name, number)
            })
            .collect::<Vec<_>>()
    };
    let (low, medium) = (table(Tier::Low), table(Tier::Medium));
    assert_eq!(low.len(), medium.len());
    for ((a, x), (b, y)) in low.into_iter().zip(medium) {
        assert_eq!(a, b);
        assert!(x <= y, "{a}");
    }
}
