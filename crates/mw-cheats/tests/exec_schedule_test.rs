use mw_cheats::exec_chain::{
    EntityRef, ExecBudget, ExecChain, ExecClause, ExecCondition, ExecContext, ExecError, ExecHost,
    StoreMode, StoreTarget,
};
use mw_cheats::func_sched::{FuncBudget, FuncError, FunctionRegistry, ScheduleMode, TickScheduler};
use mw_cheats::RangeBound;
use mw_coord::Coord;
use std::collections::BTreeMap;

#[derive(Default)]
struct MockHost {
    entities: Vec<EntityRef>,
    scores: BTreeMap<(String, String), i64>,
    blocks: BTreeMap<[Coord; 3], String>,
    ran: Vec<(String, [Coord; 3], String, f64, f64, String)>,
}

impl ExecHost for MockHost {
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
        if let StoreTarget::Score { objective, holder } = target {
            self.scores
                .insert((objective.clone(), holder.clone()), value);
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
        Ok((true, 7))
    }
}

fn score_target(holder: &str) -> StoreTarget {
    StoreTarget::Score {
        objective: "out".to_owned(),
        holder: holder.to_owned(),
    }
}

#[test]
fn execute_clause_chain_and_large_coords() {
    let fx: Coord = i64::from(i32::MAX) + 5_000;
    let fz: Coord = i64::from(i32::MIN) - 9_000;
    let ent = |id: &str, pos, yaw, pitch, dim: &str| EntityRef {
        id: id.to_owned(),
        pos,
        yaw_deg: yaw,
        pitch_deg: pitch,
        dimension: dim.to_owned(),
    };
    let mut host = MockHost {
        entities: vec![
            ent("actor_a", [fx, 64, fz], 0.0, 0.0, "overworld"),
            ent("actor_b", [fx + 10, 70, fz], 90.0, 5.0, "caverns"),
        ],
        ..MockHost::default()
    };
    let chain = ExecChain::new(vec![
        ExecClause::As("@all".to_owned()),
        ExecClause::At("actor_b".to_owned()),
        ExecClause::PositionedOffset([5, -2, 3]),
        ExecClause::In("sky".to_owned()),
        ExecClause::Rotated {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
        },
        ExecClause::Facing([fx + 15, 68, fz + 13]),
        ExecClause::Run("ping".to_owned()),
    ]);
    let root = ExecContext::new("server", [0, 0, 0], "overworld");
    let out = chain
        .execute(&root, &mut host, ExecBudget::default())
        .unwrap();
    assert!(out.success && out.invocations == 2 && out.value == 14);
    assert_eq!(host.ran[0].0, "actor_a");
    assert_eq!(host.ran[1].0, "actor_b");
    assert_eq!(host.ran[0].1, [fx + 15, 68, fz + 3]);
    assert_eq!(host.ran[0].2, "sky");
    assert!(host.ran[0].3.abs() < 1e-6 && host.ran[0].4.abs() < 1e-6);

    let overflow = ExecChain::new(vec![
        ExecClause::Positioned([Coord::MAX, 0, 0]),
        ExecClause::PositionedOffset([1, 0, 0]),
        ExecClause::Run("noop".to_owned()),
    ]);
    assert!(matches!(
        overflow.execute(&root, &mut host, ExecBudget::default()),
        Err(ExecError::InvalidClause(_))
    ));
}

#[test]
fn execute_if_unless_and_store_semantics() {
    let mut host = MockHost::default();
    let far: [Coord; 3] = [i64::from(i32::MAX) + 12, 80, 0];
    host.blocks.insert(far, "stone".to_owned());
    host.scores.insert(("pts".to_owned(), "p1".to_owned()), 10);
    let root = ExecContext::new("p1", [0, 0, 0], "overworld");
    let range = RangeBound {
        min: Some(5),
        max: Some(15),
    };
    let pass_chain = ExecChain::new(vec![
        ExecClause::Store {
            mode: StoreMode::Result,
            target: score_target("res"),
        },
        ExecClause::Store {
            mode: StoreMode::Success,
            target: score_target("ok"),
        },
        ExecClause::If(ExecCondition::Block {
            pos: far,
            block_id: "stone".to_owned(),
        }),
        ExecClause::If(ExecCondition::Score {
            objective: "pts".to_owned(),
            holder: "p1".to_owned(),
            range,
        }),
        ExecClause::Unless(ExecCondition::Custom("no".to_owned())),
        ExecClause::Run("award".to_owned()),
    ]);
    let pass = pass_chain
        .execute(&root, &mut host, ExecBudget::default())
        .unwrap();
    assert!(pass.success && pass.value == 7);
    assert_eq!(host.scores[&("out".to_owned(), "res".to_owned())], 7);
    assert_eq!(host.scores[&("out".to_owned(), "ok".to_owned())], 1);

    let fail_chain = ExecChain::new(vec![
        ExecClause::Store {
            mode: StoreMode::Result,
            target: score_target("res"),
        },
        ExecClause::Store {
            mode: StoreMode::Success,
            target: score_target("ok"),
        },
        ExecClause::Unless(ExecCondition::Block {
            pos: far,
            block_id: "stone".to_owned(),
        }),
        ExecClause::Run("never".to_owned()),
    ]);
    let fail = fail_chain
        .execute(&root, &mut host, ExecBudget::default())
        .unwrap();
    assert!(!fail.success && fail.invocations == 0);
    assert_eq!(host.scores[&("out".to_owned(), "res".to_owned())], 0);
    assert_eq!(host.scores[&("out".to_owned(), "ok".to_owned())], 0);
}

#[test]
fn execute_budget_and_depth_limits() {
    let mut host = MockHost::default();
    let root = ExecContext::new("p1", [0, 0, 0], "overworld");
    let deep = ExecChain::new(vec![
        ExecClause::In("a".to_owned()),
        ExecClause::In("b".to_owned()),
        ExecClause::In("c".to_owned()),
        ExecClause::Run("end".to_owned()),
    ]);
    let b1 = ExecBudget {
        max_steps: 100,
        max_depth: 3,
    };
    let b2 = ExecBudget {
        max_steps: 2,
        max_depth: 10,
    };
    assert!(matches!(
        deep.execute(&root, &mut host, b1),
        Err(ExecError::MaxDepthExceeded { limit: 3 })
    ));
    assert!(matches!(
        deep.execute(&root, &mut host, b2),
        Err(ExecError::StepBudgetExceeded { limit: 2 })
    ));
}

#[test]
fn function_registry_cleaning_and_recursion_guards() {
    let mut reg = FunctionRegistry::new();
    reg.register(
        "demo:entry",
        "\n  # 注释\n\n  say hello\nfunction demo:sub\n",
    )
    .unwrap();
    reg.register("demo:sub", "say world\n# tail").unwrap();
    assert_eq!(
        reg.get("demo:entry").unwrap().lines,
        vec!["say hello", "function demo:sub"]
    );
    let mut log = Vec::new();
    let rep = reg
        .run("demo:entry", FuncBudget::default(), &mut |line| {
            log.push(line.to_owned());
            Ok(())
        })
        .unwrap();
    assert_eq!(log, vec!["say hello", "say world"]);
    assert_eq!((rep.calls, rep.max_depth_seen), (2, 2));

    reg.register("demo:a", "function demo:b").unwrap();
    reg.register("demo:b", "function demo:a").unwrap();
    let budget = FuncBudget {
        max_depth: 5,
        max_steps: 100,
    };
    assert!(matches!(
        reg.run("demo:a", budget, &mut |_| Ok(())),
        Err(FuncError::MaxDepthExceeded { limit: 5, .. })
    ));
    let tiny = FuncBudget {
        max_depth: 20,
        max_steps: 3,
    };
    assert!(matches!(
        reg.run("demo:a", tiny, &mut |_| Ok(())),
        Err(FuncError::StepBudgetExceeded { limit: 3 })
    ));
}

#[test]
fn schedule_append_replace_clear_and_fifo_order() {
    let mut sched = TickScheduler::new();
    sched.schedule("f:a", 5, ScheduleMode::Append).unwrap();
    sched.schedule("f:b", 5, ScheduleMode::Append).unwrap();
    sched.schedule("f:a", 5, ScheduleMode::Append).unwrap();
    assert_eq!(sched.pending_len(), 3);

    sched.schedule("f:a", 7, ScheduleMode::Replace).unwrap();
    assert_eq!(sched.pending_len(), 2);

    sched.schedule("f:c", 5, ScheduleMode::Append).unwrap();
    assert_eq!(sched.schedule("f:c", 0, ScheduleMode::Clear).unwrap(), None);
    assert_eq!(sched.pending_len(), 2);

    assert!(sched.drain_due(4).is_empty());
    let tick5 = sched.drain_due(5);
    assert_eq!(tick5.len(), 1);
    assert_eq!(tick5[0].function_id, "f:b");
    assert!(sched.advance_one_tick().is_empty());
    let tick7 = sched.advance_one_tick();
    assert_eq!(tick7.len(), 1);
    assert_eq!(tick7[0].due_tick, 7);
    assert_eq!(tick7[0].function_id, "f:a");
    assert_eq!((sched.current_tick(), sched.pending_len()), (7, 0));
}
