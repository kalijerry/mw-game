use mw_cheats::{CollisionRule, TeamColor, TeamRegistry, MAX_TEAM_NAME_LEN};

#[test]
fn team_crud_and_single_membership_invariant() {
    let mut reg = TeamRegistry::new();
    let red = reg.create("red").unwrap();
    red.display_name = "Red Squad".to_owned();
    red.prefix = "[R] ".to_owned();
    red.suffix = "!".to_owned();
    red.color = TeamColor::Red;
    assert_eq!(red.format_name("alice"), "[R] alice!");
    assert_eq!(TeamColor::from_word("RED"), Some(TeamColor::Red));

    reg.create("blue").unwrap();

    // 重复创建与非法命名被拒绝。
    assert!(reg.create("red").is_err());
    assert!(reg.create("").is_err());
    assert!(reg.create("has space").is_err());
    let too_long = "t".repeat(MAX_TEAM_NAME_LEN + 1);
    assert!(reg.create(&too_long).is_err());

    reg.join("red", "alice").unwrap();
    reg.join("red", "bob").unwrap();
    assert!(reg.same_team("alice", "bob"));
    assert_eq!(reg.team_of("alice"), Some("red"));

    // 换队自动退出原队。
    reg.join("blue", "alice").unwrap();
    assert_eq!(reg.team_of("alice"), Some("blue"));
    assert!(!reg.get("red").unwrap().has_member("alice"));
    assert!(reg.get("blue").unwrap().has_member("alice"));
    assert!(!reg.same_team("alice", "bob"));

    // 退队与删队清理归属。
    assert_eq!(reg.leave("alice").as_deref(), Some("blue"));
    assert_eq!(reg.team_of("alice"), None);
    assert_eq!(reg.leave("alice"), None);

    reg.remove("red").unwrap();
    assert_eq!(reg.team_of("bob"), None);
    assert!(reg.remove("red").is_err());
    assert!(reg.join("red", "bob").is_err());
}

#[test]
fn friendly_fire_invisibility_and_collision_rules() {
    let mut reg = TeamRegistry::new();
    let alpha = reg.create("alpha").unwrap();
    alpha.friendly_fire = false;
    alpha.see_friendly_invisibles = true;
    alpha.collision_rule = CollisionRule::PushOtherTeams;

    let beta = reg.create("beta").unwrap();
    beta.friendly_fire = true;
    beta.see_friendly_invisibles = false;
    beta.collision_rule = CollisionRule::PushOwnTeam;

    let ghost = reg.create("ghost").unwrap();
    ghost.collision_rule = CollisionRule::Never;

    reg.join("alpha", "a1").unwrap();
    reg.join("alpha", "a2").unwrap();
    reg.join("beta", "b1").unwrap();
    reg.join("beta", "b2").unwrap();
    reg.join("ghost", "g1").unwrap();

    // 友伤开关。
    assert!(!reg.can_friendly_damage("a1", "a2"));
    assert!(reg.can_friendly_damage("b1", "b2"));
    assert!(reg.can_friendly_damage("a1", "b1"));
    assert!(reg.can_friendly_damage("solo", "a1"));

    // 同队隐身可见。
    assert!(reg.can_see_invisible("a1", "a2"));
    assert!(!reg.can_see_invisible("b1", "b2"));
    assert!(!reg.can_see_invisible("a1", "b1"));
    assert!(!reg.can_see_invisible("solo", "a1"));

    // 碰撞规则对称求值。
    assert!(!reg.effective_collision("a1", "a2")); // PushOtherTeams 同队不推
    assert!(reg.effective_collision("b1", "b2")); // PushOwnTeam 同队可推
    assert!(!reg.effective_collision("a1", "b1")); // beta 仅推同队，故异队不推
    assert!(reg.effective_collision("a1", "solo")); // solo 默认 Always，alpha 允许推异队
    assert!(!reg.effective_collision("g1", "a1")); // Never 永不推
    assert!(!reg.effective_collision("g1", "solo"));
    assert!(reg.effective_collision("solo", "other"));

    for rule in CollisionRule::ALL {
        assert_eq!(CollisionRule::from_word(rule.word()), Some(rule));
    }
}
