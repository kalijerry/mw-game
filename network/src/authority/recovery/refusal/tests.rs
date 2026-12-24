use super::*;

#[test]
fn sealed_form_round_trips_every_rule() {
    for (i, &rule) in RULES.iter().enumerate() {
        assert_eq!(rule as usize, i);
        let why = Refusal {
            rule,
            actual: -7,
            limit: 9,
            object: 11,
        };
        let sealed = why.sealed();
        assert_eq!(Refusal::decode(&sealed[NOT_EXECUTED.len()..]), why);
    }
    assert_eq!(Refusal::decode(&[]), Refusal::default());
}

#[test]
fn base_rules_keep_their_meaning_through_anyhow() {
    let out = Refusal::from_error(&Reject::OutOfReach.into());
    assert_eq!(out.rule, RefuseRule::OutOfReach);
    let direct = Refusal::reach(4.7, 4.0);
    assert_eq!(Refusal::from_error(&direct.into()), direct);
    assert_eq!(direct.to_string(), "超出触达：距离 4.7，上限 4.0");
    assert_eq!(
        direct.fields(),
        "rule=out_of_reach actual=4.70m limit=4.00m"
    );
}

#[test]
fn fixed_rule_texts_are_classified() {
    let rule = |why| Refusal::from_error(&Reject::Invalid(why).into()).rule;
    assert_eq!(rule("拾取冷却中"), RefuseRule::Cooldown);
    assert_eq!(rule("目标格已被占用"), RefuseRule::TargetOccupied);
    assert_eq!(rule(mw_mod_terrain::NO_ROOM), RefuseRule::NoRoom);
    assert_eq!(rule("需要先完成研究"), RefuseRule::Locked);
    assert_eq!(rule("没见过的说法"), RefuseRule::Unknown);
}
