use super::*;
use crate::GameMode;

fn sample_entities() -> Vec<EntitySnapshot> {
    vec![
        EntitySnapshot {
            id: 1,
            entity_type: "player".to_owned(),
            is_player: true,
            pos: [0.0, 64.0, 0.0],
            tags: vec!["vip".to_owned()],
            team: Some("red".to_owned()),
            gamemode: Some(GameMode::Survival),
            scores: vec![("kills".to_owned(), 5), ("gold".to_owned(), 100)],
        },
        EntitySnapshot {
            id: 2,
            entity_type: "player".to_owned(),
            is_player: true,
            pos: [8.0, 64.0, 0.0],
            tags: vec![],
            team: Some("blue".to_owned()),
            gamemode: Some(GameMode::Creative),
            scores: vec![("kills".to_owned(), 1)],
        },
        EntitySnapshot {
            id: 3,
            entity_type: "wolf".to_owned(),
            is_player: false,
            pos: [3.0, 64.0, 4.0],
            tags: vec!["pet".to_owned(), "vip".to_owned()],
            team: None,
            gamemode: None,
            scores: vec![("kills".to_owned(), 2)],
        },
        EntitySnapshot {
            id: 4,
            entity_type: "player".to_owned(),
            is_player: true,
            pos: [20.0, 64.0, 0.0],
            tags: vec!["vip".to_owned()],
            team: None,
            gamemode: Some(GameMode::Adventure),
            scores: vec![("kills".to_owned(), 9)],
        },
    ]
}

fn ids(list: Vec<&EntitySnapshot>) -> Vec<u64> {
    list.into_iter().map(|e| e.id).collect()
}

#[test]
fn base_selectors_and_distance_filter_work() {
    let ents = sample_entities();
    let ctx = SelectorContext {
        origin: [0.0, 64.0, 0.0],
        sender_id: Some(2),
        seed: 42,
    };

    assert_eq!(
        ids(TargetSelector::parse("@s").unwrap().eval(&ctx, &ents)),
        vec![2]
    );
    assert_eq!(
        ids(TargetSelector::parse("@p").unwrap().eval(&ctx, &ents)),
        vec![1]
    );
    assert_eq!(
        ids(TargetSelector::parse("@a").unwrap().eval(&ctx, &ents)),
        vec![1, 2, 4]
    );
    assert_eq!(
        ids(TargetSelector::parse("@e[distance=..10]")
            .unwrap()
            .eval(&ctx, &ents)),
        vec![1, 2, 3]
    );
    assert_eq!(
        ids(
            TargetSelector::parse("@e[distance=1..10,sort=nearest,limit=1]")
                .unwrap()
                .eval(&ctx, &ents)
        ),
        vec![3]
    );
}

#[test]
fn filters_tags_team_gamemode_type_volume_and_scores() {
    let ents = sample_entities();
    let ctx = SelectorContext {
        origin: [0.0, 64.0, 0.0],
        sender_id: Some(1),
        seed: 7,
    };

    assert_eq!(
        ids(TargetSelector::parse("@e[type=!player,tag=vip]")
            .unwrap()
            .eval(&ctx, &ents)),
        vec![3]
    );
    assert_eq!(
        ids(TargetSelector::parse("@a[team=]")
            .unwrap()
            .eval(&ctx, &ents)),
        vec![4]
    );
    assert_eq!(
        ids(TargetSelector::parse("@a[gamemode=!creative]")
            .unwrap()
            .eval(&ctx, &ents)),
        vec![1, 4]
    );
    assert_eq!(
        ids(TargetSelector::parse("@e[x=0,y=64,z=0,dx=10,dy=2,dz=5]")
            .unwrap()
            .eval(&ctx, &ents)),
        vec![1, 2, 3]
    );
    assert_eq!(
        ids(TargetSelector::parse("@e[scores={kills=2..8}]")
            .unwrap()
            .eval(&ctx, &ents)),
        vec![1, 3]
    );
}

#[test]
fn random_selector_is_deterministic_for_same_seed() {
    let ents = sample_entities();
    let sel = TargetSelector::parse("@r").unwrap();
    let a = SelectorContext {
        origin: [0.0, 64.0, 0.0],
        sender_id: None,
        seed: 12345,
    };
    assert_eq!(ids(sel.eval(&a, &ents)), ids(sel.eval(&a, &ents)));
    assert_eq!(
        ids(TargetSelector::parse("@a[sort=furthest,limit=2]")
            .unwrap()
            .eval(&a, &ents)),
        vec![4, 2]
    );
}

#[test]
fn rejects_invalid_selector_syntax_and_values() {
    assert!(TargetSelector::parse("@x").is_err());
    assert!(TargetSelector::parse("@a[limit=0]").is_err());
    assert!(TargetSelector::parse("@e[distance=-1..5]").is_err());
    assert!(TargetSelector::parse("@e[scores={bad}]").is_err());
    assert!(TargetSelector::parse("@e[distance=..]").is_err());
    assert!(TargetSelector::parse("@e[unknown=1]").is_err());
    assert!(TargetSelector::parse("@a[sort=sideways]").is_err());
}
