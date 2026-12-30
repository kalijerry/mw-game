use mw_cheats::exec_chain::{
    parse_execute_chain, parse_execute_chain_with_limit, EntityRef, ExecBudget, ExecClause,
    ExecCondition, ExecContext, ExecError, ExecHost, StoreMode, StoreTarget,
};
use mw_cheats::RangeBound;
use mw_coord::Coord;
use std::collections::BTreeMap;

#[derive(Default)]
struct RecordingHost {
    entities: Vec<EntityRef>,
    blocks: BTreeMap<[Coord; 3], String>,
    scores: BTreeMap<(String, String), i64>,
    custom_stores: BTreeMap<String, i64>,
    ran: Vec<(String, [Coord; 3], String, f64, f64, String)>,
}

impl ExecHost for RecordingHost {
    fn resolve_entities(
        &mut self,
        _ctx: &ExecContext,
        selector: &str,
    ) -> Result<Vec<EntityRef>, ExecError> {
        Ok(self
            .entities
            .iter()
            .filter(|e| selector == "@all" || e.id == selector)
            .cloned()
            .collect())
    }

    fn test_condition(
        &mut self,
        _ctx: &ExecContext,
        cond: &ExecCondition,
    ) -> Result<bool, ExecError> {
        Ok(match cond {
            ExecCondition::Entity(id) => self.entities.iter().any(|e| e.id == *id),
            ExecCondition::Block { pos, block_id } => {
                self.blocks.get(pos).map(String::as_str) == Some(block_id.as_str())
            }
            ExecCondition::Score {
                objective,
                holder,
                range,
            } => self
                .scores
                .get(&(objective.clone(), holder.clone()))
                .is_some_and(|v| range.contains(*v)),
            ExecCondition::Custom(flag) => flag == "ok",
        })
    }

    fn store_value(
        &mut self,
        _ctx: &ExecContext,
        target: &StoreTarget,
        value: i64,
    ) -> Result<(), ExecError> {
        match target {
            StoreTarget::Score { objective, holder } => {
                self.scores
                    .insert((objective.clone(), holder.clone()), value);
            }
            StoreTarget::Custom(key) => {
                self.custom_stores.insert(key.clone(), value);
            }
        }
        Ok(())
    }

    fn run_command(&mut self, ctx: &ExecContext, cmd: &str) -> Result<(bool, i64), ExecError> {
        self.ran.push((
            ctx.executor.clone(),
            ctx.pos,
            ctx.dimension.clone(),
            ctx.yaw_deg,
            ctx.pitch_deg,
            cmd.to_owned(),
        ));
        Ok((true, 42))
    }
}

#[test]
fn parses_all_clauses_and_preserves_run_tail() {
    let far_x: Coord = i64::from(i32::MAX) + 12_345;
    let far_z: Coord = i64::from(i32::MIN) - 67_890;
    let input = format!(
        "/execute as @all at actor_a positioned {far_x} 64 {far_z} positioned ~ ~-2 ~5 \
         rotated 90.5 -15.25 facing {far_x} 70 {far_z} in sky \
         if entity actor_a if block {far_x} 62 {far_z} stone \
         if score actor_a pts matches 1..10 unless custom nope \
         store result score actor_a out store success custom ok_flag \
         run say  \"if   nested\"  payload   "
    );
    let chain = parse_execute_chain(&input).unwrap();
    assert_eq!(
        chain.clauses,
        vec![
            ExecClause::As("@all".to_owned()),
            ExecClause::At("actor_a".to_owned()),
            ExecClause::Positioned([far_x, 64, far_z]),
            ExecClause::PositionedOffset([0, -2, 5]),
            ExecClause::Rotated {
                yaw_deg: 90.5,
                pitch_deg: -15.25,
            },
            ExecClause::Facing([far_x, 70, far_z]),
            ExecClause::In("sky".to_owned()),
            ExecClause::If(ExecCondition::Entity("actor_a".to_owned())),
            ExecClause::If(ExecCondition::Block {
                pos: [far_x, 62, far_z],
                block_id: "stone".to_owned(),
            }),
            ExecClause::If(ExecCondition::Score {
                objective: "pts".to_owned(),
                holder: "actor_a".to_owned(),
                range: RangeBound {
                    min: Some(1),
                    max: Some(10),
                },
            }),
            ExecClause::Unless(ExecCondition::Custom("nope".to_owned())),
            ExecClause::Store {
                mode: StoreMode::Result,
                target: StoreTarget::Score {
                    objective: "out".to_owned(),
                    holder: "actor_a".to_owned(),
                },
            },
            ExecClause::Store {
                mode: StoreMode::Success,
                target: StoreTarget::Custom("ok_flag".to_owned()),
            },
            ExecClause::Run("say  \"if   nested\"  payload".to_owned()),
        ]
    );
}

#[test]
fn accepts_execute_without_slash_and_bare_clauses() {
    let with_word = parse_execute_chain("execute as p1 run ping").unwrap();
    let bare = parse_execute_chain("as p1 run ping").unwrap();
    let with_slash = parse_execute_chain("  /execute as p1 run ping  ").unwrap();
    assert_eq!(with_word, bare);
    assert_eq!(with_word, with_slash);
    assert_eq!(
        with_word.clauses,
        vec![
            ExecClause::As("p1".to_owned()),
            ExecClause::Run("ping".to_owned()),
        ]
    );
}

#[test]
fn parsed_chain_executes_end_to_end() {
    let fx: Coord = i64::from(i32::MAX) + 5_000;
    let fz: Coord = i64::from(i32::MIN) - 9_000;
    let mut host = RecordingHost {
        entities: vec![
            EntityRef {
                id: "actor_a".to_owned(),
                pos: [fx, 64, fz],
                yaw_deg: 0.0,
                pitch_deg: 0.0,
                dimension: "overworld".to_owned(),
            },
            EntityRef {
                id: "actor_b".to_owned(),
                pos: [fx + 10, 70, fz],
                yaw_deg: 90.0,
                pitch_deg: 0.0,
                dimension: "caverns".to_owned(),
            },
        ],
        blocks: BTreeMap::from([([fx + 10, 68, fz + 3], "basalt".to_owned())]),
        scores: BTreeMap::from([(("pts".to_owned(), "actor_a".to_owned()), 7)]),
        ..RecordingHost::default()
    };

    let cmd = format!(
        "/execute store result score host total store success custom ran_ok \
         as @all at actor_b positioned ~ ~-2 ~3 in sky \
         if block {bx} 68 {bz} basalt if score actor_a pts matches 5.. \
         unless custom bad run award  points",
        bx = fx + 10,
        bz = fz + 3
    );
    let chain = parse_execute_chain(&cmd).unwrap();
    let root = ExecContext::new("server", [0, 0, 0], "overworld");
    let outcome = chain
        .execute(&root, &mut host, ExecBudget::default())
        .unwrap();

    assert!(outcome.success);
    assert_eq!(outcome.invocations, 2);
    assert_eq!(outcome.value, 84);
    assert_eq!(host.scores[&("total".to_owned(), "host".to_owned())], 84);
    assert_eq!(host.custom_stores["ran_ok"], 1);
    assert_eq!(host.ran.len(), 2);
    assert_eq!(host.ran[0].0, "actor_a");
    assert_eq!(host.ran[0].1, [fx + 10, 68, fz + 3]);
    assert_eq!(host.ran[0].2, "sky");
    assert_eq!(host.ran[0].5, "award  points");
}

#[test]
fn parses_single_and_open_score_ranges() {
    let exact = parse_execute_chain("if score p obj matches 5 run ok").unwrap();
    let upper = parse_execute_chain("if score p obj matches ..5 run ok").unwrap();
    let lower = parse_execute_chain("if score p obj matches -3.. run ok").unwrap();
    assert_eq!(
        exact.clauses[0],
        ExecClause::If(ExecCondition::Score {
            objective: "obj".to_owned(),
            holder: "p".to_owned(),
            range: RangeBound {
                min: Some(5),
                max: Some(5),
            },
        })
    );
    assert_eq!(
        upper.clauses[0],
        ExecClause::If(ExecCondition::Score {
            objective: "obj".to_owned(),
            holder: "p".to_owned(),
            range: RangeBound {
                min: None,
                max: Some(5),
            },
        })
    );
    assert_eq!(
        lower.clauses[0],
        ExecClause::If(ExecCondition::Score {
            objective: "obj".to_owned(),
            holder: "p".to_owned(),
            range: RangeBound {
                min: Some(-3),
                max: None,
            },
        })
    );
}

#[test]
fn rejects_invalid_syntax_bounds_and_dos_depth() {
    let bad_inputs = [
        "",
        "   ",
        "/execute",
        "execute   ",
        "/execute bogus arg",
        "/execute as",
        "/execute at",
        "/execute positioned 1 2",
        "/execute positioned ~1 2 3",
        "/execute positioned 1.5 2 3",
        "/execute positioned 999999999999999999999999 0 0",
        "/execute positioned ~999999999999999999999999 ~ ~",
        "/execute rotated NaN 0",
        "/execute rotated 0 inf",
        "/execute rotated -inf 0",
        "/execute rotated abc 0",
        "/execute facing 1 2",
        "/execute facing 1 2 nope",
        "/execute in",
        "/execute if",
        "/execute if unknown foo",
        "/execute if block 1 2 3",
        "/execute if score p obj equals 1..2",
        "/execute if score p obj matches ..",
        "/execute if score p obj matches 10..5",
        "/execute store maybe score p obj",
        "/execute store result bogus key",
        "/execute store result score p",
        "/execute run",
        "/execute run    ",
    ];
    for raw in bad_inputs {
        let err = parse_execute_chain(raw);
        assert!(
            matches!(err, Err(ExecError::InvalidClause(_))),
            "expected InvalidClause for {raw:?}, got {err:?}"
        );
    }

    let deep = "/execute in a in b in c run ok";
    assert!(matches!(
        parse_execute_chain_with_limit(deep, 3),
        Err(ExecError::MaxDepthExceeded { limit: 3 })
    ));
    assert!(parse_execute_chain_with_limit(deep, 4).is_ok());
}
