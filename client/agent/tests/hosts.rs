//! 本地宿主上的整段脚本：放箱子、整格搬东西，试玩场景发模式和道具（#3346）。

use mw_agent::{handle, AgentProfile, OpenOptions, Session};
use serde_json::{json, Value};

fn open(trial: Option<&str>) -> Session {
    Session::open(&OpenOptions {
        seed: Some(7),
        trial: trial.map(str::to_owned),
        creative: false,
        dir: None,
        flat: true,
        profile: AgentProfile::Dev,
        replay_out: None,
        ..OpenOptions::default()
    })
    .expect("应能打开世界")
}

fn ok(s: &mut Session, req: Value) -> Value {
    let r = handle(s, &req);
    assert_eq!(r["ok"], json!(true), "请求 {req} 失败：{r}");
    r
}

/// 脚边搭一只箱子，放进去几块土，记下看到的东西。
fn chest_script(s: &mut Session) -> Vec<Value> {
    ok(s, json!({"cmd": "agent.wait", "seconds": 0.5}));
    let p = ok(s, json!({"cmd": "agent.state"}))["player"]["pos"].clone();
    let cell = |i: usize| p[i].as_f64().unwrap().floor() as i64;
    let chest = [cell(0), cell(1), cell(2) - 2];
    ok(s, json!({"cmd": "agent.command", "text": "/give dirt 16"}));
    ok(
        s,
        json!({"cmd": "agent.set_blocks", "blocks": [{"pos": chest, "block": "chest"}]}),
    );
    let around = ok(
        s,
        json!({"cmd": "agent.blocks", "center": chest, "radius": 1}),
    );
    let opened = ok(s, json!({"cmd": "agent.interact", "pos": chest}));
    assert_eq!(opened["window"], "chest", "{opened}");
    // 整格移进箱子。
    let held = ok(s, json!({"cmd": "agent.inventory"}))["slots"][0]["slot"].clone();
    ok(
        s,
        json!({"cmd": "agent.action", "type": "container", "pos": chest, "kind": 1, "slot": held, "count": 16}),
    );
    let window = ok(s, json!({"cmd": "agent.window"}));
    let inventory = ok(s, json!({"cmd": "agent.inventory"}));
    vec![
        around["blocks"].clone(),
        window["slots"].clone(),
        inventory["slots"].clone(),
    ]
}

#[test]
fn a_chest_script_moves_the_stack_into_the_chest() {
    let [_, window, inventory] = <[Value; 3]>::try_from(chest_script(&mut open(None))).unwrap();
    assert_eq!(window, json!([{"slot": 0, "item": "dirt", "count": 16}]));
    assert_eq!(inventory, json!([]));
}

#[test]
fn a_trial_hands_out_its_mode_and_items() {
    let trial = mw_trials::GROUPS
        .iter()
        .flat_map(|g| g.trials)
        .find(|t| !t.items.is_empty())
        .unwrap();
    let mut s = open(Some(trial.id));
    let state = ok(&mut s, json!({"cmd": "agent.state"}));
    let creative = state["mode"]
        .as_str()
        .unwrap()
        .eq_ignore_ascii_case("creative");
    assert_eq!(creative, trial.creative, "{state}");
    let inventory = ok(&mut s, json!({"cmd": "agent.inventory"}))["slots"].to_string();
    for (item, _) in trial.items {
        let short = item.strip_prefix("base:").unwrap_or(item);
        assert!(inventory.contains(short), "缺 {item}：{inventory}");
    }
}
