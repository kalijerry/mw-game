use mw_cheats::{
    DisplaySlot, ObjectiveCriterion, RangeBound, ScoreEntry, Scoreboard, MAX_SCORE_NAME_LEN,
};

#[test]
fn objective_lifecycle_and_display_slots() {
    let mut sb = Scoreboard::new();
    sb.add_objective("points", ObjectiveCriterion::Dummy, "Points")
        .unwrap();
    sb.add_objective("round", ObjectiveCriterion::Dummy, "")
        .unwrap();
    assert_eq!(sb.objective("round").unwrap().display_name, "round");

    // 重复注册与非法命名均被拒绝。
    assert!(sb
        .add_objective("points", ObjectiveCriterion::Dummy, "Dup")
        .is_err());
    assert!(sb
        .add_objective("", ObjectiveCriterion::Dummy, "Empty")
        .is_err());
    assert!(sb
        .add_objective("bad name", ObjectiveCriterion::Dummy, "Space")
        .is_err());
    let too_long = "a".repeat(MAX_SCORE_NAME_LEN + 1);
    assert!(sb
        .add_objective(&too_long, ObjectiveCriterion::Dummy, "Long")
        .is_err());

    // 显示槽位绑定与解析。
    assert_eq!(
        DisplaySlot::from_word("sidebar"),
        Some(DisplaySlot::Sidebar)
    );
    assert_eq!(DisplaySlot::from_word("LIST"), Some(DisplaySlot::List));
    assert_eq!(
        DisplaySlot::from_word("below_name"),
        Some(DisplaySlot::BelowName)
    );
    assert_eq!(DisplaySlot::from_word("unknown"), None);

    sb.set_display(DisplaySlot::Sidebar, Some("points"))
        .unwrap();
    sb.set_display(DisplaySlot::BelowName, Some("points"))
        .unwrap();
    assert_eq!(sb.display(DisplaySlot::Sidebar), Some("points"));
    assert_eq!(
        sb.displayed_objective(DisplaySlot::BelowName).unwrap().name,
        "points"
    );
    assert!(sb.set_display(DisplaySlot::List, Some("missing")).is_err());
    assert_eq!(sb.display(DisplaySlot::List), None);

    // 删除目标会联动清空指向它的槽位。
    sb.remove_objective("points").unwrap();
    assert_eq!(sb.display(DisplaySlot::Sidebar), None);
    assert_eq!(sb.display(DisplaySlot::BelowName), None);
    assert!(sb.remove_objective("points").is_err());
}

#[test]
fn score_ops_sorting_range_and_overflow() {
    let mut sb = Scoreboard::new();
    sb.add_objective("score", ObjectiveCriterion::Dummy, "Score")
        .unwrap();

    sb.set_score("score", "lin", 10).unwrap();
    sb.set_score("score", "chen", 20).unwrap();
    sb.add_score("score", "an", 20).unwrap();
    sb.sub_score("score", "bo", 5).unwrap();
    assert_eq!(sb.score("score", "bo").unwrap(), Some(-5));

    // 分数降序、同分按持有者字典序升序。
    let all = sb.objective("score").unwrap().sorted_scores();
    assert_eq!(
        all,
        vec![
            ScoreEntry {
                holder: "an".to_owned(),
                value: 20,
            },
            ScoreEntry {
                holder: "chen".to_owned(),
                value: 20,
            },
            ScoreEntry {
                holder: "lin".to_owned(),
                value: 10,
            },
            ScoreEntry {
                holder: "bo".to_owned(),
                value: -5,
            },
        ]
    );

    let mid = sb
        .query_range(
            "score",
            RangeBound {
                min: Some(0),
                max: Some(15),
            },
        )
        .unwrap();
    assert_eq!(mid.len(), 1);
    assert_eq!(mid[0].holder, "lin");

    // 溢出保护：不修改原值。
    sb.set_score("score", "edge", i64::MAX).unwrap();
    assert!(sb.add_score("score", "edge", 1).is_err());
    assert_eq!(sb.score("score", "edge").unwrap(), Some(i64::MAX));

    sb.set_score("score", "low", i64::MIN).unwrap();
    assert!(sb.sub_score("score", "low", 1).is_err());
    assert_eq!(sb.score("score", "low").unwrap(), Some(i64::MIN));

    assert_eq!(sb.reset_score("score", "lin").unwrap(), Some(10));
    assert_eq!(sb.score("score", "lin").unwrap(), None);
}

#[test]
fn trigger_one_shot_grant_and_overflow_safety() {
    let mut sb = Scoreboard::new();
    sb.add_objective("plain", ObjectiveCriterion::Dummy, "Plain")
        .unwrap();
    sb.add_objective("ready", ObjectiveCriterion::Trigger, "Ready")
        .unwrap();

    // 非 trigger 目标不允许授权或触发。
    assert!(sb.enable_trigger("plain", "p1").is_err());
    assert!(sb.trigger_inc("plain", "p1").is_err());

    // 未授权时触发失败。
    assert!(sb.trigger_inc("ready", "p1").is_err());

    // 授权后仅能触发一次，随后自动回收授权。
    sb.enable_trigger("ready", "p1").unwrap();
    assert!(sb.objective("ready").unwrap().is_trigger_enabled("p1"));
    assert_eq!(sb.trigger_inc("ready", "p1").unwrap(), 1);
    assert!(!sb.objective("ready").unwrap().is_trigger_enabled("p1"));
    assert!(sb.trigger_inc("ready", "p1").is_err());

    // 溢出时不消耗授权、不改变分数。
    sb.set_score("ready", "p1", i64::MAX).unwrap();
    sb.enable_trigger("ready", "p1").unwrap();
    assert!(sb.trigger("ready", "p1", 1).is_err());
    assert_eq!(sb.score("ready", "p1").unwrap(), Some(i64::MAX));
    assert!(sb.objective("ready").unwrap().is_trigger_enabled("p1"));
}
