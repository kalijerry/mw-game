//! 节点上的实物件：装上扣背包、拆下退回、缺件整条拒绝、创造模式不动背包。
mod basekit;

use basekit::terrain::STONE;
use basekit::*;
use mw_actions::factory::{run_factory, FactoryRequest, FactoryStages, FactoryViews};
use mw_actions::Outcome;
use mw_mod_factory::{FactoryOp, FactoryRead, Kind};
use mw_runtime::action::{Reason, Reject};
use mw_world::Coord;
use std::sync::Arc;

/// 节点上现有的件和操作之后的件，都由用例直接给。
struct Node {
    now: Vec<String>,
    after: Vec<String>,
}

impl FactoryRead for Node {
    fn rev(&self) -> u64 {
        1
    }
    fn room(&self, _kind: Kind, _pos: [Coord; 3], _item: &str) -> Option<u32> {
        None
    }
    fn configurable(&self, _pos: [Coord; 3], _spec: &str) -> bool {
        true
    }
    fn module_change(
        &self,
        _pos: [Coord; 3],
        _kind: Kind,
        _spec: &str,
    ) -> Option<(Vec<String>, Vec<String>)> {
        Some((self.now.clone(), self.after.clone()))
    }
}

fn node(now: &[&str], after: &[&str]) -> Node {
    let own = |l: &[&str]| l.iter().map(|&s| s.to_owned()).collect();
    Node {
        now: own(now),
        after: own(after),
    }
}

fn world(items: &[(&str, u32)]) -> World {
    let json = r#"{"items":[
        {"key":"stone","name":"石头","category":"block","max_stack":64},
        {"key":"route_slot_kit","name":"扩位件","category":"device","max_stack":64},
        {"key":"route_mod_desk","name":"请求台模块","category":"device","max_stack":64}
    ]}"#;
    let mut w = World::new();
    w.reg = Arc::new(mw_items::ItemRegistry::from_json(json).unwrap());
    w.players = mw_mod_player::PlayersState::new(w.reg.clone());
    w.join(ME, items);
    w.put_block(AHEAD, STONE);
    w
}

fn run(w: &mut World, f: &Node) -> Result<Outcome<FactoryStages>, Reject> {
    let base = w.request(ME, mw_actions::Action::Pickup { drop_id: 0 });
    let req = FactoryRequest {
        player: ME,
        op: base.op,
        now_ms: base.now_ms,
        seq: base.seq,
        action: FactoryOp {
            kind: Kind::Configure,
            pos: AHEAD,
            item: "route:clear".into(),
            n: 1,
        },
        expect: Vec::new(),
    };
    let views = FactoryViews {
        base: w.views(),
        factory: f,
        seat: None,
    };
    let out = run_factory(&views, &req)?;
    assert!(out
        .ledger
        .check_conservation(&[Reason::Consume, Reason::Spawn])
        .is_ok());
    mw_mod_player::commit(&mut w.players, out.stages.base.player.clone(), req.now_ms);
    Ok(out)
}

#[test]
fn installing_takes_the_item_and_removing_returns_it() {
    let mut w = world(&[("route_mod_desk", 2)]);
    run(&mut w, &node(&[], &["route_mod_desk"])).unwrap();
    assert_eq!(w.count_in_inv(ME, "route_mod_desk"), 1);
    let full = node(&["route_slot_kit", "route_mod_desk"], &[]);
    run(&mut w, &full).unwrap();
    assert_eq!(w.count_in_inv(ME, "route_mod_desk"), 2);
    assert_eq!(w.count_in_inv(ME, "route_slot_kit"), 1);
}

#[test]
fn a_missing_item_refuses_the_whole_change() {
    let mut w = world(&[("route_mod_desk", 1)]);
    let before = w.digest();
    let want = node(&[], &["route_mod_desk", "route_slot_kit"]);
    assert!(run(&mut w, &want).is_err());
    assert_eq!(w.digest(), before);
}

#[test]
fn creative_mode_leaves_the_bag_alone() {
    let mut w = world(&[]);
    w.go_creative(ME, &[]);
    let out = run(&mut w, &node(&[], &["route_mod_desk"])).unwrap();
    assert!(out.ledger.0.is_empty());
}
