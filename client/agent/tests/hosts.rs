//! 同一段脚本在本地宿主和旧单机上各跑一遍，背包、方块和箱子内容应当一致（#3346）。

use mw_agent::{handle, AgentProfile, OpenOptions, Session};
use serde_json::{json, Value};

fn open(classic: bool, trial: Option<&str>) -> Session {
    Session::open(&OpenOptions {
        seed: Some(7),
        trial: trial.map(str::to_owned),
        creative: false,
        dir: None,
        flat: true,
        classic,
        profile: AgentProfile::Dev,
        replay_out: None,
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
fn a_chest_script_ends_the_same_on_both_hosts() {
    let classic = chest_script(&mut open(true, None));
    let hosted = chest_script(&mut open(false, None));
    assert_eq!(classic, hosted);
}

#[test]
fn a_trial_hands_out_the_same_mode_and_items() {
    let id = mw_trials::GROUPS
        .iter()
        .flat_map(|g| g.trials)
        .find(|t| !t.items.is_empty())
        .unwrap()
        .id;
    let seen = |classic| {
        let mut s = open(classic, Some(id));
        let state = ok(&mut s, json!({"cmd": "agent.state"}));
        let inventory = ok(&mut s, json!({"cmd": "agent.inventory"}));
        (state["mode"].clone(), inventory["slots"].clone())
    };
    assert_eq!(seen(true), seen(false));
}
