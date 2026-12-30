//! `/execute` 条件链、批改命令规划与定时调度的 `network` 侧集成契约测试。
//! 仅使用纯内存确定性状态（无墙钟/线程/FS I/O），世界坐标固定 64 位 [`Coord`]。

use mw_cheats::bulk_cmd::{
    plan_clone, plan_fill, plan_setblock, BlockBox, BulkCmdError, CloneMode, FillCellAction,
    FillMode, SetblockAction, SetblockMode,
};
use mw_cheats::exec_chain::{
    parse_execute_chain, parse_execute_chain_with_limit, EntityRef, ExecBudget, ExecChain,
    ExecClause, ExecCondition, ExecContext, ExecError, ExecHost, StoreTarget,
};
use mw_cheats::func_sched::{
    FuncBudget, FuncError, FunctionRegistry, ScheduleMode, ScheduledTask, TickScheduler,
};
use mw_coord::Coord;

#[derive(Default)]
struct StubHost {
    entities: Vec<EntityRef>,
    blocks: Vec<([Coord; 3], &'static str)>,
    scores: Vec<(&'static str, &'static str, i64)>,
    flags: Vec<&'static str>,
    runs: Vec<(String, [Coord; 3], String, String)>,
    stores: Vec<(StoreTarget, i64)>,
}

impl ExecHost for StubHost {
    fn resolve_entities(
        &mut self,
        _: &ExecContext,
        sel: &str,
    ) -> Result<Vec<EntityRef>, ExecError> {
        Ok(self
            .entities
            .iter()
            .filter(|e| sel == "@all" || e.id == sel)
            .cloned()
            .collect())
    }

    fn test_condition(&mut self, ctx: &ExecContext, c: &ExecCondition) -> Result<bool, ExecError> {
        Ok(match c {
            ExecCondition::Entity(sel) => self.entities.iter().any(|e| e.id == *sel),
            ExecCondition::Block { pos, block_id } => {
                self.blocks.iter().any(|(p, id)| p == pos && id == block_id)
            }
            ExecCondition::Score {
                objective,
                holder,
                range,
            } => self.scores.iter().any(|(o, h, v)| {
                o == objective
                    && h == holder
                    && range.min.is_none_or(|lo| *v >= lo)
                    && range.max.is_none_or(|hi| *v <= hi)
            }),
            ExecCondition::Custom(k) => {
                ctx.dimension == "overworld" && self.flags.iter().any(|f| f == k)
            }
        })
    }

    fn store_value(&mut self, _: &ExecContext, t: &StoreTarget, v: i64) -> Result<(), ExecError> {
        self.stores.push((t.clone(), v));
        Ok(())
    }

    fn run_command(&mut self, ctx: &ExecContext, cmd: &str) -> Result<(bool, i64), ExecError> {
        self.runs.push((
            ctx.executor.clone(),
            ctx.pos,
            ctx.dimension.clone(),
            cmd.into(),
        ));
        Ok((true, 7))
    }
}

fn alpha_entity() -> EntityRef {
    EntityRef {
        id: "alpha".into(),
        pos: [10_000_000_000, 64, -20_000_000_000],
        yaw_deg: 90.0,
        pitch_deg: 0.0,
        dimension: "overworld".into(),
    }
}

fn sched_put(s: &mut TickScheduler, id: &str, delay: u64, mode: ScheduleMode) -> ScheduledTask {
    s.schedule(id, delay, mode).unwrap().unwrap()
}

#[test]
fn exec_chain_as_at_positioned_if_unless_run_contract() {
    let mut host = StubHost {
        entities: vec![alpha_entity()],
        blocks: vec![([10_000_000_003, 66, -20_000_000_001], "stone")],
        scores: vec![("pts", "alpha", 12)],
        flags: vec!["flag_ok"],
        ..StubHost::default()
    };
    let root = ExecContext::new("srv", [0; 3], "overworld");
    let cmd = "/execute as alpha at alpha positioned ~3 ~2 ~-1 \
        if block 10000000003 66 -20000000001 stone \
        if score alpha pts matches 10..20 \
        unless entity ghost store result score alpha out run ping";
    let out = parse_execute_chain(cmd)
        .unwrap()
        .execute(&root, &mut host, ExecBudget::default())
        .unwrap();
    assert!(out.success && out.value == 7 && out.invocations == 1);
    let expected_pos: [Coord; 3] = [10_000_000_003, 66, -20_000_000_001];
    assert_eq!(
        host.runs,
        vec![(
            "alpha".into(),
            expected_pos,
            "overworld".into(),
            "ping".into()
        )]
    );
    assert_eq!(
        host.stores,
        vec![(
            StoreTarget::Score {
                objective: "out".into(),
                holder: "alpha".into()
            },
            7
        )]
    );
}

#[test]
fn exec_chain_failure_branches_and_budget_guards() {
    let mut host = StubHost {
        entities: vec![alpha_entity()],
        flags: vec!["a", "b", "c"],
        ..StubHost::default()
    };
    let root = ExecContext::new("srv", [0; 3], "overworld");
    let run = |cmd, h: &mut StubHost, b| parse_execute_chain(cmd).unwrap().execute(&root, h, b);
    let def = ExecBudget::default();
    assert_eq!(
        run("/execute if entity missing run boom", &mut host, def)
            .unwrap()
            .invocations,
        0
    );
    assert_eq!(
        run("/execute unless custom a run boom", &mut host, def)
            .unwrap()
            .invocations,
        0
    );
    assert!(host.runs.is_empty());

    let deep = "/execute if custom a if custom b if custom c run noop";
    assert_eq!(
        parse_execute_chain_with_limit(deep, 3),
        Err(ExecError::MaxDepthExceeded { limit: 3 })
    );
    let d_err = run(
        deep,
        &mut host,
        ExecBudget {
            max_steps: 100,
            max_depth: 3,
        },
    );
    assert_eq!(d_err, Err(ExecError::MaxDepthExceeded { limit: 3 }));
    let s_err = run(
        deep,
        &mut host,
        ExecBudget {
            max_steps: 2,
            max_depth: 16,
        },
    );
    assert_eq!(s_err, Err(ExecError::StepBudgetExceeded { limit: 2 }));

    let overflow = ExecChain::new(vec![
        ExecClause::Positioned([Coord::MAX, 0, 0]),
        ExecClause::PositionedOffset([1, 0, 0]),
        ExecClause::Run("noop".into()),
    ]);
    assert!(matches!(
        overflow.execute(&root, &mut host, ExecBudget::default()),
        Err(ExecError::InvalidClause(_))
    ));
}

#[test]
fn bulk_cmd_setblock_fill_and_clone_contract() {
    let far: [Coord; 3] = [Coord::MAX - 2, Coord::MIN + 1, 1_000_000_000_000];
    let sb = plan_setblock(far, " basalt ", SetblockMode::parse_word("KEEP").unwrap()).unwrap();
    assert_eq!(
        (sb.pos, sb.block.as_str(), sb.action),
        (far, "basalt", SetblockAction::PlaceIfAir)
    );
    assert_eq!(
        plan_setblock(far, "  ", SetblockMode::Replace),
        Err(BulkCmdError::EmptyBlockId)
    );

    let huge = BlockBox::from_corners([Coord::MIN; 3], [Coord::MAX; 3]);
    assert_eq!(huge.volume(), None);
    assert_eq!(
        plan_fill(huge.min, huge.max, "stone", FillMode::Replace, 16),
        Err(BulkCmdError::VolumeOverflow)
    );

    let (a, b): ([Coord; 3], [Coord; 3]) = ([Coord::MAX - 2, 0, 0], [Coord::MAX, 2, 2]);
    let over = plan_fill(a, b, "stone", FillMode::Replace, 26);
    assert_eq!(
        over,
        Err(BulkCmdError::VolumeExceeded {
            requested: 27,
            limit: 26
        })
    );
    let hollow = plan_fill(b, a, "glass", FillMode::Hollow, 27).unwrap();
    let h2 = plan_fill(a, b, "glass", FillMode::Hollow, 27).unwrap();
    let clears = hollow
        .cells
        .iter()
        .filter(|c| c.action == FillCellAction::ClearInterior)
        .count();
    let outline = plan_fill(a, b, "glass", FillMode::Outline, 27).unwrap();
    assert_eq!(
        (&hollow, hollow.volume, hollow.cells[0].pos),
        (&h2, 27, [Coord::MAX - 2, 0, 0])
    );
    assert_eq!((clears, outline.cells.len()), (1, 26));

    let cl = |b: [Coord; 3], dst, mode| plan_clone([0; 3], b, dst, mode, 16);
    assert_eq!(
        cl([2, 0, 0], [1, 0, 0], CloneMode::Replace),
        Err(BulkCmdError::OverlapForbidden)
    );
    let forced = cl([2, 0, 0], [1, 0, 0], CloneMode::Force).unwrap();
    assert!(forced.overlapped && forced.reverse_axes == [true, false, false]);
    assert_eq!(
        (forced.steps[0].src, forced.steps[0].dst),
        ([2, 0, 0], [3, 0, 0])
    );
    assert!(cl([1, 0, 0], [10, 0, 0], CloneMode::Masked)
        .unwrap()
        .steps
        .iter()
        .all(|s| s.skip_air));
    assert_eq!(
        cl([1, 0, 0], [Coord::MAX, 0, 0], CloneMode::Replace),
        Err(BulkCmdError::DestOutOfBounds)
    );
}

#[test]
fn func_sched_fifo_replace_clear_and_tick_overflow() {
    let mut s = TickScheduler::new();
    let t1 = sched_put(&mut s, "pack:a", 5, ScheduleMode::Append);
    let t2 = sched_put(&mut s, "pack:b", 5, ScheduleMode::Append);
    let t3 = sched_put(&mut s, "pack:a", 10, ScheduleMode::Append);
    assert!(t1.due_tick == 5 && t1.seq < t2.seq && t2.seq < t3.seq);
    assert!(s.drain_due(4).is_empty());
    let due5: Vec<String> = s.drain_due(5).into_iter().map(|t| t.function_id).collect();
    assert_eq!(due5, vec!["pack:a", "pack:b"]);

    let rep = sched_put(&mut s, "pack:a", 2, ScheduleMode::Replace);
    assert_eq!((rep.due_tick, s.pending_len()), (7, 1));
    assert_eq!(s.schedule("pack:a", 1, ScheduleMode::Clear).unwrap(), None);
    assert_eq!(s.pending_len(), 0);

    let mut hi = TickScheduler::new();
    assert!(hi.drain_due(u64::MAX - 3).is_empty());
    assert_eq!(
        sched_put(&mut hi, "pack:edge", 100, ScheduleMode::Append).due_tick,
        u64::MAX
    );
    assert_eq!(hi.drain_due(u64::MAX)[0].function_id, "pack:edge");

    let mut reg = FunctionRegistry::new();
    reg.register("ns:loop", "function ns:loop").unwrap();
    let res = reg.run(
        "ns:loop",
        FuncBudget {
            max_depth: 3,
            max_steps: 32,
        },
        &mut |_| Ok(()),
    );
    assert!(matches!(
        res,
        Err(FuncError::MaxDepthExceeded { limit: 3, .. })
    ));
}
