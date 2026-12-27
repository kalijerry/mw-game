use mw_mainline::{AttackStage, WardenState, WARDEN_P2_DAMAGE};

#[test]
fn last_pillar_cancels_a_pending_blow_only_once() {
    let mut boss = WardenState::spawn(0);
    boss.advance(0, true);
    for i in 0..3 {
        boss.destroy_crystal(i);
        assert!(matches!(boss.attack, AttackStage::WindingUp { .. }));
    }
    boss.destroy_crystal(3);
    assert_eq!(boss.advance(600, true).attack_damage, 0);
    assert_eq!(boss.attack, AttackStage::Cooldown { ends_ms: 1800 });
    boss.advance(1800, true);
    boss.advance(1801, true);
    assert!(!boss.destroy_crystal(3).destroyed);
    assert_eq!(boss.advance(2201, true).attack_damage, WARDEN_P2_DAMAGE);
}
