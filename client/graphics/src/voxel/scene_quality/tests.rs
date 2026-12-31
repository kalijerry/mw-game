use super::*;
use crate::shader_check::validate;

const LAYERED: [Tier; 4] = [Tier::Low, Tier::Medium, Tier::High, Tier::Top];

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
    for tier in LAYERED {
        let source = ShaderPack::builtin_for(tier).source;
        for name in STEPS.concat() {
            let head = format!("const {name} = ");
            assert_eq!(source.matches(&head).count(), 1, "{tier:?} {name}");
            assert_eq!(steps(tier).matches(&head).count(), 1, "{tier:?} {name}");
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
