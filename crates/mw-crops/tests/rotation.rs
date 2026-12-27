//! 选育、病害与矿层的边界。
use mw_crops::{field_yield, inherit_traits, mineral_fiber, Traits, WILD_TRAITS};
use mw_genome::SeqRoller;

#[test]
fn matched_traits_stabilize_and_unlock_mineral_fiber() {
    let parent = Traits {
        growth: 4,
        fruit: 8,
        resist: 8,
    };
    let child = inherit_traits(parent, parent, &mut SeqRoller::new(&[9000, 0, 9000]));
    let expected = Traits {
        growth: 6,
        ..parent
    };
    assert_eq!(child, expected);
    let iron = Some("base:ore_iron");
    assert_eq!(mineral_fiber("fiber", WILD_TRAITS, iron), None);
    assert_eq!(mineral_fiber("wheat", child, iron), None);
    assert_eq!(mineral_fiber("fiber", child, None), None);
    assert_eq!(mineral_fiber("fiber", child, iron), Some("iron_dust"));
    assert_eq!(
        mineral_fiber("fiber", child, Some("base:ore_copper")),
        Some("copper_dust")
    );
}

#[test]
fn disease_starts_on_third_harvest_and_rotation_breaks_it() {
    assert_eq!(field_yield(3, 2, 0, false), 3);
    assert_eq!(field_yield(3, 2, 1, true), 3);
    assert_eq!(field_yield(3, 2, 2, true), 2);
    assert_eq!(field_yield(1, 2, 3, true), 1);
    assert_eq!(field_yield(3, 5, 3, true), 3);
    assert_eq!(field_yield(3, 2, 0, true), 4);
}

#[test]
fn three_selected_generations_from_wild_fiber_reach_the_ore_threshold() {
    let mut parents = WILD_TRAITS;
    for expected in [4, 6, 8] {
        let mut rolls = SeqRoller::new(&[5000, 9000, 9000]);
        parents = inherit_traits(parents, parents, &mut rolls);
        assert_eq!((parents.fruit, parents.resist), (expected, expected));
    }
    let dust = mineral_fiber("fiber", parents, Some("base:ore_iron"));
    assert_eq!(dust, Some("iron_dust"));
}
