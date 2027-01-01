//! Pure-CPU integration tests for `mw-net-glue` public wiring helpers:
//! edit/command mapping, scene conversion, window slot translation,
//! strict lost-op mode, fill/chain high-`Coord` wiring, and determinism.

use mw_items::craft_plan::{ChainCraftSpec, ChainStepSpec, MAX_CHAIN_CONTAINERS};
use mw_net::{SceneDrop, SessionCmd, VaultOp};
use mw_net_glue::{
    chain_authority_cmd, chain_from_ui_action, edit_cmd, fail_on_lost_ops, fill_action,
    fill_authority_cmd, remote_actor, scene_drop, session_cmd, translate, translate_each,
    window_cmd, Window, MAX_OWNER_VIEW,
};
use mw_network::authority::{AuthorityCommand, WildActor};
use mw_play::{Action, ContainerOp, InvOp, RemoteClick, RemoteCmd, FROM_CURSOR};
use mw_ui::action::FillMode;
use mw_ui::slot_ops::{
    SlotOp, KIND_CLICK, KIND_CRAFT, KIND_PLACE, KIND_QUICK, KIND_SORT, KIND_THROW,
};
use mw_ui::slots::{Region, FILTER_MODE, FILTER_STRIDE, FILTER_SWITCH};
use mw_ui::UiAction;
use mw_world::{Coord, LOOK_NONE, LOOK_USE_ONLY};

const HI: [Coord; 3] = [1_000_000_000_000, -4_200_000_000, 9_000_000_000_000];
const ALT: [Coord; 3] = [-8_500_000_000_000, 64, 3_333_333_333_333];

fn op(region: Region, kind: u8, slot: u16, slot2: u16, button: u8, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot,
        slot2,
        button,
        count,
    }
}

fn use_cmd(pos: [Coord; 3], face: u8, hand: u8, look: u8) -> SessionCmd {
    SessionCmd::UseBlock {
        pos,
        face,
        hand,
        look,
    }
}

#[test]
fn edit_and_session_cmd_preserve_high_coords_and_flags() {
    let click = RemoteClick {
        pos: ALT,
        face: 3,
        hand: 1,
        look: 7,
    };
    assert_eq!(
        edit_cmd(HI, "base:air", None),
        SessionCmd::BreakBlock { pos: HI }
    );
    assert_eq!(
        edit_cmd(HI, "base:air", Some(click)),
        SessionCmd::BreakChain { pos: ALT }
    );
    assert_eq!(
        edit_cmd(HI, "base:stone", None),
        SessionCmd::PlaceBlock {
            pos: HI,
            block: "base:stone".into(),
        }
    );
    assert_eq!(
        edit_cmd(HI, "base:stairs", Some(click)),
        use_cmd(ALT, 3, 1, 7)
    );

    for cmd in [
        RemoteCmd::VacuumCard { pos: HI },
        RemoteCmd::ToolUse { pos: HI },
        RemoteCmd::FarmSweep { pos: HI },
    ] {
        assert_eq!(session_cmd(cmd), use_cmd(HI, 2, 0, LOOK_NONE));
    }
    assert_eq!(
        session_cmd(RemoteCmd::UseBlock { pos: HI, face: 5 }),
        use_cmd(HI, 5, 0, LOOK_USE_ONLY)
    );
    assert_eq!(
        session_cmd(RemoteCmd::CutFace { pos: HI, face: 4 }),
        SessionCmd::Vault {
            pos: HI,
            op: VaultOp::CutFace { face: 4 },
        }
    );
    assert_eq!(
        session_cmd(RemoteCmd::Casting {
            text: "x".into(),
            pour: true,
        }),
        SessionCmd::Intent {
            system: "casting".into(),
            verb: "pour".into(),
            arg: "x".into(),
        }
    );
    assert_eq!(
        session_cmd(RemoteCmd::Container {
            pos: HI,
            kind: 5,
            slot: 9,
            count: 16,
        }),
        SessionCmd::Container {
            pos: HI,
            kind: 5,
            slot: 9,
            count: 16,
            expect_rev: 0,
        }
    );
    assert_eq!(
        session_cmd(RemoteCmd::Area(Some([HI, ALT]), true)),
        SessionCmd::Area(Some([HI, ALT]), true)
    );
}

#[test]
fn scene_drop_and_actor_preserve_high_coords_and_metadata() {
    let drop = SceneDrop {
        id: 77,
        pos_mm: HI,
        local_pos_mm: ALT,
        dim: "base:overworld".into(),
        space_id: Some(9),
        frame: "space:9".into(),
        time_ms: 42_000,
        version: 13,
        item: "base:iron".into(),
        count: 64,
    };
    let d = scene_drop(drop.clone());
    assert_eq!((d.id, d.pos_mm, d.local_pos_mm), (77, HI, ALT));
    assert_eq!(
        (d.space_id, d.frame.as_str(), d.count),
        (Some(9), "space:9", 64)
    );
    assert_eq!(
        (d.time_ms, d.version, d.dim, d.item),
        (42_000, 13, drop.dim, drop.item)
    );

    let actor = WildActor {
        id: 88,
        kind: "base:hound".into(),
        pos_mm: ALT,
        vel_mm_s: [250, -100, 50],
        yaw_mdeg: -90_000,
        hurt_seq: 5,
        down: true,
    };
    let a = remote_actor(actor);
    assert_eq!((a.id, a.kind.as_str(), a.pos_mm), (88, "base:hound", ALT));
    assert_eq!(
        (a.vel_mm_s, a.yaw_mdeg, a.hurt_seq, a.down),
        ([250, -100, 50], -90_000, 5, true)
    );
}

#[test]
fn window_translate_covers_regions_atomicity_and_strict_mode() {
    let f_mode = (FILTER_STRIDE * 2 + FILTER_MODE) as u16;
    let f_switch = (FILTER_STRIDE + FILTER_SWITCH) as u16;
    let ops = [
        op(Region::Player, KIND_THROW, 0, 0, 0, 5),
        op(Region::PackFilter, KIND_CLICK, f_mode, 0, 0, 0),
        op(Region::PackFilter, KIND_QUICK, f_switch, 0, 0, 0),
        op(Region::Result, KIND_CRAFT, 0, 3, 1, 0),
    ];
    let acts = translate(&ops, Window::Inventory).expect("inventory batch");
    assert_eq!(acts, translate(&ops, Window::Inventory).unwrap());
    assert_eq!(
        acts[1],
        Action::Inv(InvOp {
            kind: 10,
            slot: 2,
            slot2: 0,
            button: 1,
        })
    );
    assert_eq!(
        acts[2],
        Action::Inv(InvOp {
            kind: 10,
            slot: 1,
            slot2: 0,
            button: 2,
        })
    );
    assert_eq!(acts[3], Action::Craft { dim: 3, mode: 1 });
    assert_eq!(
        window_cmd(acts[0].clone(), [120, 340]),
        Some(RemoteCmd::Throw {
            from: FROM_CURSOR,
            count: 5,
            aim: [120, 340],
        })
    );
    assert!(window_cmd(Action::Break { pos: HI, face: 0 }, [0, 0]).is_none());

    let overflow = [
        op(Region::Player, KIND_SORT, 0, 0, 0, 0),
        op(Region::Player, KIND_PLACE, 0, 0, 0, 256),
    ];
    assert!(translate(&overflow, Window::Inventory).is_none());
    let armor_place = [op(Region::Armor, KIND_PLACE, 0, 0, 0, 1)];
    assert!(translate(&armor_place, Window::Inventory).is_none());

    let quick_in = op(Region::Player, KIND_QUICK, 5, 0, 0, 8);
    let expected = |pos| Action::Container {
        pos,
        op: ContainerOp {
            kind: 5,
            slot: 5,
            count: 8,
        },
    };
    assert_eq!(
        translate(&[quick_in], Window::Container(HI)).unwrap()[0],
        expected(HI)
    );
    assert_eq!(
        translate(&[quick_in], Window::Furnace(ALT)).unwrap()[0],
        expected(ALT)
    );

    fail_on_lost_ops();
    let ignored = [
        op(Region::Player, KIND_QUICK, 0, 0, 0, 0),
        op(Region::Player, KIND_PLACE, 0, 0, 0, 0),
        op(Region::Player, KIND_THROW, 0, 0, 0, 0),
        op(Region::Machine, KIND_CLICK, 1, 0, 0, 0),
        quick_in,
    ];
    assert!(translate_each(&ignored, Window::Machine).is_empty());
}

#[test]
fn fill_and_chain_adapters_roundtrip_high_coords() {
    let boxes: Vec<[Coord; 3]> = (0..12).map(|i| [HI[0] + i, 64, HI[2]]).collect();
    let fill_ui = UiAction::FillRecipe {
        recipe_id: "base:chest".into(),
        dim: 3,
        mode: FillMode::MaxBatch,
    };
    let fill_auth = fill_authority_cmd(&fill_ui, boxes.clone()).expect("fill auth");
    let wire = fill_auth.encode().expect("encode fill");
    assert_eq!(
        AuthorityCommand::decode(&wire).expect("decode fill"),
        fill_auth
    );
    assert!(fill_action(String::new(), 3, FillMode::Once, vec![]).is_none());
    assert!(fill_action("bad id".into(), 2, FillMode::Once, vec![]).is_none());

    let chain_ui = UiAction::ChainCraft(ChainCraftSpec {
        dim: 3,
        steps: vec![ChainStepSpec {
            recipe_id: "base:stick".into(),
            runs: 3,
        }],
        containers: vec![],
        reuse_held: true,
    });
    let chain_act = chain_from_ui_action(&chain_ui, boxes.clone()).expect("chain act");
    let Action::ChainCraft(ref truncated) = chain_act else {
        panic!("expected ChainCraft");
    };
    assert_eq!(truncated.containers.len(), MAX_CHAIN_CONTAINERS);
    assert_eq!(truncated.containers[0], [HI[0], 64, HI[2]]);
    let chain_auth = chain_authority_cmd(&chain_ui, boxes).expect("chain auth");
    let wire = chain_auth.encode().expect("encode chain");
    assert_eq!(
        AuthorityCommand::decode(&wire).expect("decode chain"),
        chain_auth
    );
    assert!(MAX_OWNER_VIEW[0] > 0 && MAX_OWNER_VIEW[1] > 0);
}
