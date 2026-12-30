//! `/execute` 逻辑链与 `/setblock`、`/fill`、`/clone` 聊天前端接线集成测试。
//!
//! 串联 `mw_chat::exec_parse` 解析、`mw_cheats::exec_chain` 确定性求值与
//! `mw_cheats::bulk_cmd` 规划，覆盖 64 位大/负坐标、相对偏移、边界溢出及异常语法拒绝。

use mw_chat::exec_parse::{
    parse_chat_exec, parse_clone, parse_execute, parse_fill, parse_setblock, ChatExecParseError,
    ParsedExecCmd,
};
use mw_cheats::bulk_cmd::{
    BlockPos, BulkCmdError, CloneMode, FillCellAction, SetblockAction, SetblockMode,
    DEFAULT_BULK_LIMIT,
};
use mw_cheats::exec_chain::{
    EntityRef, ExecBudget, ExecClause, ExecCondition, ExecContext, ExecError, ExecHost, StoreMode,
    StoreTarget,
};

#[derive(Default)]
struct Host {
    entities: Vec<EntityRef>,
    score: i64,
    stored: Vec<(String, i64)>,
    executed: Vec<(ExecContext, String)>,
}

impl ExecHost for Host {
    fn resolve_entities(
        &mut self,
        _: &ExecContext,
        sel: &str,
    ) -> Result<Vec<EntityRef>, ExecError> {
        Ok(self
            .entities
            .iter()
            .filter(|e| sel == "@a" || sel == "@s" || e.id == sel)
            .cloned()
            .collect())
    }

    fn test_condition(&mut self, _: &ExecContext, cond: &ExecCondition) -> Result<bool, ExecError> {
        Ok(match cond {
            ExecCondition::Entity(sel) => self.entities.iter().any(|e| sel == "@a" || e.id == *sel),
            ExecCondition::Block { pos, block_id } => {
                pos[0] == 9_000_000_000 && pos[2] == -9_000_000_000 && block_id == "base:beacon"
            }
            ExecCondition::Score { range, .. } => {
                range.min.is_none_or(|lo| self.score >= lo)
                    && range.max.is_none_or(|hi| self.score <= hi)
            }
            ExecCondition::Custom(k) => k == "flag",
        })
    }

    fn store_value(
        &mut self,
        _: &ExecContext,
        target: &StoreTarget,
        val: i64,
    ) -> Result<(), ExecError> {
        let key = match target {
            StoreTarget::Score { objective, holder } => format!("{holder}:{objective}"),
            StoreTarget::Custom(k) => k.clone(),
        };
        self.stored.push((key, val));
        Ok(())
    }

    fn run_command(&mut self, ctx: &ExecContext, cmd: &str) -> Result<(bool, i64), ExecError> {
        self.executed.push((ctx.clone(), cmd.to_owned()));
        let parsed = parse_chat_exec(cmd)
            .map_err(|e| ExecError::Host(e.to_string()))?
            .ok_or_else(|| ExecError::Host(format!("unhandled: {cmd}")))?;
        let n = match parsed {
            ParsedExecCmd::Setblock(r) => {
                let p = r.into_plan().map_err(|e| ExecError::Host(e.to_string()))?;
                assert_eq!(p.action, SetblockAction::BreakAndPlace);
                1
            }
            ParsedExecCmd::Fill(r) => {
                let p = r.into_plan(DEFAULT_BULK_LIMIT);
                p.map_err(|e| ExecError::Host(e.to_string()))?.cells.len() as i64
            }
            ParsedExecCmd::Clone(r) => {
                let p = r.into_plan(DEFAULT_BULK_LIMIT);
                p.map_err(|e| ExecError::Host(e.to_string()))?.steps.len() as i64
            }
            ParsedExecCmd::Execute(_) => return Err(ExecError::Host("nested execute".to_owned())),
        };
        Ok((true, n))
    }
}

fn ent(id: &str, pos: BlockPos, dim: &str) -> EntityRef {
    EntityRef {
        id: id.to_owned(),
        pos,
        yaw_deg: 0.0,
        pitch_deg: 0.0,
        dimension: dim.to_owned(),
    }
}

#[test]
fn execute_full_chain_wires_into_bulk_cmd_planning() {
    let input = concat!(
        "/execute as @a at @s positioned ~10 ~-2 ~-5 rotated 90 -15 ",
        "in sky_realm if block 9000000000 64 -9000000000 base:beacon ",
        "unless custom blocked store result score builder count ",
        "store success custom ok run ",
        "/fill -5000000002 70 5000000002 -5000000000 72 5000000000 base:slate outline"
    );
    let Some(ParsedExecCmd::Execute(chain)) = parse_chat_exec(input).expect("parse ok") else {
        panic!("expected Execute");
    };
    assert_eq!(chain.clauses.len(), 10);
    assert_eq!(chain.clauses[2], ExecClause::PositionedOffset([10, -2, -5]));
    assert!(matches!(
        chain.clauses[7],
        ExecClause::Store {
            mode: StoreMode::Result,
            ..
        }
    ));
    assert!(matches!(
        chain.clauses[8],
        ExecClause::Store {
            mode: StoreMode::Success,
            ..
        }
    ));

    let mut host = Host {
        entities: vec![ent("builder", [9_000_000_000, 64, -9_000_000_000], "main")],
        score: 3,
        ..Host::default()
    };
    let root = ExecContext::new("server", [0, 0, 0], "main");
    let out = chain
        .execute(&root, &mut host, ExecBudget::default())
        .expect("eval ok");
    assert!(out.success);
    assert_eq!((out.invocations, out.value), (1, 26));
    let ctx = &host.executed[0].0;
    assert_eq!(ctx.executor, "builder");
    assert_eq!(ctx.pos, [9_000_000_010, 62, -9_000_000_005]);
    assert_eq!((ctx.yaw_deg, ctx.pitch_deg), (90.0, -15.0));
    assert_eq!(ctx.dimension, "sky_realm");
    assert_eq!(
        host.stored,
        vec![("ok".to_owned(), 1), ("builder:count".to_owned(), 26)]
    );
}

#[test]
fn execute_positioned_offset_overflow_and_facing_large_coords() {
    let mut host = Host::default();
    let cases = [
        (
            "execute positioned ~1 ~ ~ run /setblock 0 0 0 base:stone destroy",
            [i64::MAX, 0, 0],
        ),
        (
            "execute positioned ~ ~-1 ~ run /setblock 0 0 0 base:stone destroy",
            [0, i64::MIN, 0],
        ),
    ];
    for (cmd, pos) in cases {
        let ctx = ExecContext::new("p1", pos, "main");
        let err = parse_execute(cmd)
            .expect("parse")
            .execute(&ctx, &mut host, ExecBudget::default())
            .expect_err("overflow");
        assert!(matches!(err, ExecError::InvalidClause(m) if m.contains("overflow")));
    }

    let face_cmd = "/execute positioned -8000000000 100 0 facing 8000000000 100 0 run /setblock -8000000000 100 0 base:lamp DESTROY";
    let root = ExecContext::new("p1", [0, 0, 0], "main");
    let out = parse_execute(face_cmd)
        .expect("parse facing")
        .execute(&root, &mut host, ExecBudget::default())
        .expect("ok");
    assert_eq!(out.value, 1);
    assert!((host.executed[0].0.yaw_deg + 90.0).abs() < 1e-6);
    assert!(host.executed[0].0.pitch_deg.abs() < 1e-6);
}

#[test]
fn setblock_fill_clone_64bit_extremes_and_headless_prefixes() {
    let (min_s, max_s) = (i64::MIN.to_string(), i64::MAX.to_string());
    let Some(ParsedExecCmd::Setblock(sb)) = parse_chat_exec(&format!(
        "  setblock  {min_s} 0 {max_s}  base:marker  Destroy "
    ))
    .expect("sb") else {
        panic!("expected Setblock")
    };
    assert_eq!(
        (sb.pos, sb.mode),
        ([i64::MIN, 0, i64::MAX], SetblockMode::Destroy)
    );
    assert_eq!(
        sb.into_plan().expect("plan").action,
        SetblockAction::BreakAndPlace
    );

    let fill_args: Vec<&str> =
        "-10000000000 10 -10000000000 -10000000001 11 -10000000001 base:glass KEEP"
            .split_whitespace()
            .collect();
    let plan = parse_fill(&fill_args)
        .expect("fill")
        .into_plan(DEFAULT_BULK_LIMIT)
        .expect("plan");
    assert_eq!(
        (plan.area.min, plan.volume),
        ([-10_000_000_001, 10, -10_000_000_001], 8)
    );
    assert_eq!(plan.cells[0].pos, [-10_000_000_001, 10, -10_000_000_001]);
    assert_eq!(plan.cells[1].pos, [-10_000_000_000, 10, -10_000_000_001]);
    assert!(plan
        .cells
        .iter()
        .all(|c| c.action == FillCellAction::PlaceIfAir));
    let over = parse_fill(&["0", "0", "0", "2", "2", "2", "base:stone", "destroy"])
        .expect("fill")
        .into_plan(8)
        .unwrap_err();
    assert_eq!(
        over,
        BulkCmdError::VolumeExceeded {
            requested: 27,
            limit: 8
        }
    );
    let ovf = parse_fill(&[&min_s, &min_s, &min_s, &max_s, &max_s, &max_s, "base:stone"])
        .expect("fill")
        .into_plan(DEFAULT_BULK_LIMIT)
        .unwrap_err();
    assert_eq!(ovf, BulkCmdError::VolumeOverflow);

    let masked_cmd = "clone -5000000000 60 5000000000 -5000000001 61 5000000001 -5000000010 60 5000000000 masked";
    let Some(ParsedExecCmd::Clone(masked)) = parse_chat_exec(masked_cmd).expect("masked") else {
        panic!("expected Clone")
    };
    assert_eq!(masked.mode, CloneMode::Masked);
    let mp = masked.into_plan(DEFAULT_BULK_LIMIT).expect("mp");
    assert!(!mp.overlapped && mp.reverse_axes == [false; 3] && mp.steps.iter().all(|s| s.skip_air));
    assert_eq!(
        parse_clone(&["0", "0", "0", "2", "2", "2", "1", "0", "0", "masked"])
            .unwrap()
            .into_plan(DEFAULT_BULK_LIMIT)
            .unwrap_err(),
        BulkCmdError::OverlapForbidden
    );
    let fp = parse_clone(&["0", "0", "0", "2", "2", "2", "1", "-1", "0", "FORCE"])
        .unwrap()
        .into_plan(DEFAULT_BULK_LIMIT)
        .unwrap();
    assert!(fp.overlapped && fp.reverse_axes == [true, false, false]);
    assert_eq!((fp.steps[0].src, fp.steps[0].dst), ([2, 0, 0], [3, -1, 0]));
    assert_eq!(
        parse_clone(&["0", "0", "0", "1", "0", "0", &max_s, "0", "0"])
            .unwrap()
            .into_plan(DEFAULT_BULK_LIMIT)
            .unwrap_err(),
        BulkCmdError::DestOutOfBounds
    );
}

#[test]
fn rejects_malformed_execute_syntax_and_formats_errors() {
    let bad = [
        "/execute",
        "/execute positioned ~1 2 3 run say hi",
        "/execute rotated nan 0 run say hi",
        "/execute rotated 0 inf run say hi",
        "/execute if score p1 pts equals 5 run say hi",
        "/execute if score p1 pts matches .. run say hi",
        "/execute if score p1 pts matches 10..2 run say hi",
        "/execute store maybe score p1 pts run say hi",
        "/execute as @a run   ",
    ];
    for input in bad {
        let err = parse_execute(input).expect_err(input);
        assert!(matches!(
            err,
            ChatExecParseError::Execute(ExecError::InvalidClause(_))
        ));
        assert!(!err.to_string().is_empty());
    }
    assert!(parse_setblock(&["100", "bad", "0", "base:stone"])
        .unwrap_err()
        .to_string()
        .contains("64-bit"));
}
