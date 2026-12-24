//! `inspect` 的单元测试：解析 `mw-diag/1` 文本中的生物状态与改动来源。

use super::*;

#[test]
fn parses_diag_text_for_mob_and_history() {
    let sample = "\
mw-diag/1 build=dev os=mac gpu=m mode=local start_utc=unknown span=0.00s
== summary ==
finding severity=info code=inspect_ok target=mob id=7 history=2 basis=measured
== inspect ==
mob id=7 kind=base:mob_wanderer pos=(12.30,64.00,-8.50) hp=8 max_hp=10 cooldown=450ms target=p1 down=false hurt_seq=2 game_ms=12340ms basis=measured
== history ==
change seq=42 t=12340ms cause=blast target=mob id=7 owner=p1 detail=\"blast hurt\" basis=measured
change seq=17 t=4100ms cause=player target=block pos=(12,64,-8) player=p1 op=9 detail=\"place base:stone\" basis=measured
";
    let view = Inspect::from_diag_text(sample).expect("应能解析");
    let mob = view.snapshot.mob.as_ref().expect("应带生物状态");
    assert_eq!(mob.hp, Some(8));
    assert_eq!(mob.max_hp, Some(10));
    assert_eq!(mob.cooldown_left_ms, Some(450));
    assert_eq!(mob.target.as_deref(), Some("p1"));
    assert_eq!(view.snapshot.history.len(), 2);
    assert!(matches!(
        view.snapshot.history[0].cause,
        ChangeCause::Blast { owner: 1 }
    ));
}

#[test]
fn short_section_marker_and_extra_pos_parts_do_not_panic() {
    assert!(Inspect::from_diag_text("== ==\n").is_err());
    assert_eq!(parse_pos_i64("(1,2,3,4)"), None);
    assert_eq!(parse_pos_mm("(1.0,2.0,3.0,4.0)"), None);
}
