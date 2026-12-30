//! `mw_chat::exec_parse` 确定性集成测试：`/execute` 转发与 `/setblock`、`/fill`、`/clone` 校验。

use mw_chat::exec_parse::{
    parse_chat_exec, parse_clone, parse_execute, parse_execute_with_limit, parse_fill,
    parse_setblock, ChatExecParseError, ParsedExecCmd,
};
use mw_cheats::bulk_cmd::{
    BulkCmdError, CloneMode, FillMode, SetblockAction, SetblockMode, DEFAULT_BULK_LIMIT,
};
use mw_cheats::exec_chain::{ExecClause, ExecCondition, ExecError, StoreMode, StoreTarget};

#[test]
fn forwards_execute_chain_and_preserves_64bit_coords() {
    let chain = parse_chat_exec(
        "/execute as @a positioned 9000000000 64 -9000000000 if score p1 pts matches 1..5 store result score p1 out run say hi",
    )
    .expect("valid execute")
    .expect("matched execute");
    let ParsedExecCmd::Execute(chain) = chain else {
        panic!("expected Execute variant");
    };
    assert_eq!(chain.clauses.len(), 5);
    assert_eq!(chain.clauses[0], ExecClause::As("@a".to_owned()));
    assert_eq!(
        chain.clauses[1],
        ExecClause::Positioned([9_000_000_000, 64, -9_000_000_000])
    );
    assert!(matches!(
        &chain.clauses[2],
        ExecClause::If(ExecCondition::Score { objective, holder, .. })
            if objective == "pts" && holder == "p1"
    ));
    assert_eq!(
        chain.clauses[3],
        ExecClause::Store {
            mode: StoreMode::Result,
            target: StoreTarget::Score {
                objective: "out".to_owned(),
                holder: "p1".to_owned(),
            },
        }
    );
    assert_eq!(chain.clauses[4], ExecClause::Run("say hi".to_owned()));
}

#[test]
fn execute_limit_and_invalid_clause_propagate() {
    let err = parse_execute_with_limit("/execute as @a at @s run say hi", 2).unwrap_err();
    assert_eq!(
        err,
        ChatExecParseError::Execute(ExecError::MaxDepthExceeded { limit: 2 })
    );

    let err = parse_execute("/execute unknown foo").unwrap_err();
    assert!(matches!(
        err,
        ChatExecParseError::Execute(ExecError::InvalidClause(_))
    ));
}

#[test]
fn setblock_parses_default_and_explicit_modes_with_64bit_coords() {
    let req = parse_setblock(&["5000000000", "70", "-5000000000", "base:stone"]).unwrap();
    assert_eq!(req.pos, [5_000_000_000, 70, -5_000_000_000]);
    assert_eq!(req.block, "base:stone");
    assert_eq!(req.mode, SetblockMode::Replace);

    let plan = req.into_plan().unwrap();
    assert_eq!(plan.action, SetblockAction::Place);

    let parsed = parse_chat_exec("/setblock 1 2 3 base:glass KEEP")
        .unwrap()
        .unwrap();
    let ParsedExecCmd::Setblock(keep_req) = parsed else {
        panic!("expected Setblock variant");
    };
    assert_eq!(keep_req.mode, SetblockMode::Keep);
    assert_eq!(
        keep_req.into_plan().unwrap().action,
        SetblockAction::PlaceIfAir
    );
}

#[test]
fn fill_parses_modes_and_builds_plan() {
    let req = parse_fill(&["0", "0", "0", "2", "2", "2", "base:brick", "hollow"]).unwrap();
    assert_eq!(req.from, [0, 0, 0]);
    assert_eq!(req.to, [2, 2, 2]);
    assert_eq!(req.mode, FillMode::Hollow);

    let plan = req.into_plan(DEFAULT_BULK_LIMIT).unwrap();
    assert_eq!(plan.volume, 27);
    assert_eq!(plan.cells.len(), 27);

    let parsed = parse_chat_exec("/fill 1 2 3 4 5 6 base:wood")
        .unwrap()
        .unwrap();
    let ParsedExecCmd::Fill(default_req) = parsed else {
        panic!("expected Fill variant");
    };
    assert_eq!(default_req.mode, FillMode::Replace);
}

#[test]
fn clone_parses_modes_and_enforces_overlap_guard() {
    let req = parse_clone(&["0", "0", "0", "1", "1", "1", "1", "0", "0"]).unwrap();
    assert_eq!(req.mode, CloneMode::Replace);
    assert_eq!(
        req.into_plan(DEFAULT_BULK_LIMIT).unwrap_err(),
        BulkCmdError::OverlapForbidden
    );

    let parsed = parse_chat_exec("/clone 0 0 0 1 1 1 1 0 0 force")
        .unwrap()
        .unwrap();
    let ParsedExecCmd::Clone(force_req) = parsed else {
        panic!("expected Clone variant");
    };
    assert_eq!(force_req.mode, CloneMode::Force);
    let plan = force_req.into_plan(DEFAULT_BULK_LIMIT).unwrap();
    assert!(plan.overlapped);
    assert_eq!(plan.steps.len(), 8);
}

#[test]
fn rejects_bad_arg_counts_coords_modes_and_block_ids() {
    assert_eq!(
        parse_setblock(&["1", "2", "3"]),
        Err(ChatExecParseError::InvalidArgCount {
            command: "setblock",
            expected: "4 or 5",
            got: 3,
        })
    );
    assert_eq!(
        parse_fill(&["0", "0", "0", "1", "1", "1"]),
        Err(ChatExecParseError::InvalidArgCount {
            command: "fill",
            expected: "7 or 8",
            got: 6,
        })
    );
    assert_eq!(
        parse_clone(&["0", "0", "0", "1", "1", "1", "2", "2"]),
        Err(ChatExecParseError::InvalidArgCount {
            command: "clone",
            expected: "9 or 10",
            got: 8,
        })
    );

    assert_eq!(
        parse_setblock(&["9999999999999999999999", "0", "0", "base:stone"]),
        Err(ChatExecParseError::InvalidCoord {
            axis: "x",
            raw: "9999999999999999999999".to_owned(),
        })
    );
    assert_eq!(
        parse_setblock(&["0", "1.5", "0", "base:stone"]),
        Err(ChatExecParseError::InvalidCoord {
            axis: "y",
            raw: "1.5".to_owned(),
        })
    );
    assert_eq!(
        parse_setblock(&["0", "0", "0", "   "]),
        Err(ChatExecParseError::InvalidBlockId("   ".to_owned()))
    );
    assert_eq!(
        parse_fill(&["0", "0", "0", "1", "1", "1", "base:stone", "bogus"]),
        Err(ChatExecParseError::Bulk(BulkCmdError::InvalidMode(
            "bogus".to_owned()
        )))
    );
    assert_eq!(
        parse_clone(&["0", "0", "0", "1", "1", "1", "5", "5", "5", "nope"]),
        Err(ChatExecParseError::Bulk(BulkCmdError::InvalidMode(
            "nope".to_owned()
        )))
    );
}

#[test]
fn non_exec_chat_lines_return_none() {
    assert_eq!(parse_chat_exec("").unwrap(), None);
    assert_eq!(parse_chat_exec("   ").unwrap(), None);
    assert_eq!(parse_chat_exec("hello world").unwrap(), None);
    assert_eq!(parse_chat_exec("/help").unwrap(), None);
    assert_eq!(parse_chat_exec("/tp 0 64 0").unwrap(), None);
}
