use super::*;

#[test]
fn tiers_are_read_from_the_suffix() {
    assert_eq!(machine_tier("base:crusher"), ("base:crusher", 1));
    assert_eq!(machine_tier("base:crusher_t3"), ("base:crusher", 3));
    assert_eq!(machine_tier("base:bee_tray"), ("base:bee_tray", 1));
    assert_eq!(tier_name("crusher", 2), "crusher_t2");
}
