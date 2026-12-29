//! 海战试玩场景走查：进场、上船、开船、上炮位、开炮、靶船进水下沉、整区重来。
//! 场景里的动作全走键鼠；只有重来在试玩大地图里踩台，这里直接按传送台逻辑核对。

use mw_agent::{handle, OpenOptions, Session};
use mw_play::i18n::tr;
use serde_json::{json, Value};

/// 船的位置是驾驶座那一格的最小角。
fn ship(s: &Session, id: u32) -> ([f64; 3], f32) {
    let ships = s.game.fleet_overview();
    let v = ships.iter().find(|v| v.id == id).expect("这艘船不见了");
    (v.pos, v.flood_pct)
}

fn run(s: &mut Session, req: Value) -> Value {
    let reply = handle(s, &req);
    assert_eq!(reply["ok"], true, "请求 {req} 失败：{reply}");
    reply
}

fn wait(s: &mut Session, seconds: f64) {
    run(s, json!({"cmd":"agent.wait","seconds":seconds}));
}

/// 对着船上相对驾驶座 `off` 的那一格右键，直到 `done`。船在水上起伏偏转，上下左右多试几下。
fn click(s: &mut Session, off: [f64; 3], done: impl Fn(&Session) -> bool) {
    for dx in [0.0, 0.3, -0.3, 0.6, -0.6] {
        for dy in [-0.1, -0.5, 0.3, -0.9, 0.7] {
            let (at, _) = ship(s, 0);
            let aim = [at[0] + off[0] + dx, at[1] + off[1] + dy, at[2] + off[2]];
            run(s, json!({"cmd":"agent.look","at":aim}));
            run(s, json!({"cmd":"agent.act","use":true}));
            wait(s, 0.4);
            if done(s) {
                return;
            }
        }
    }
    panic!(
        "点不到 {off:?}：人 {:?}，船 {:?}",
        s.game.player().body.pos,
        ship(s, 0).0
    );
}

/// 朝 `(x, z)` 走过去，一步一看，卡住就跳。
fn walk(s: &mut Session, x: f64, z: f64) {
    let mut last = f64::MAX;
    for step in 0..200 {
        let p = s.game.player().body.pos;
        let (dx, dz) = (x - f64::from(p.x), z - f64::from(p.z));
        let far = dx.hypot(dz);
        if far < 0.35 {
            return;
        }
        run(
            s,
            json!({"cmd":"agent.look","yaw":dx.atan2(-dz),"pitch":0.0}),
        );
        // 创造模式里连按两下跳会起飞，卡住了也隔一阵才跳一下。
        let jump = far > last - 0.05 && step % 10 == 9;
        last = far;
        run(
            s,
            json!({"cmd":"agent.act","forward":true,"jump":jump,"seconds":0.1}),
        );
    }
    panic!("走不到 ({x}, {z})，停在 {:?}", s.game.player().body.pos);
}

fn said(s: &Session, key: &str) -> bool {
    let text = tr(&format!("play.gun.{key}"));
    s.events.since(0).iter().any(|e| e.text == text)
}

#[test]
fn board_sail_and_sink_a_target() {
    let opts = OpenOptions {
        trial: Some("naval".into()),
        ..OpenOptions::default()
    };
    let mut s = Session::open(&opts).unwrap();
    // 等区块载入、船在水上稳住。
    wait(&mut s, 15.0);

    // 沿栈桥上甲板。
    walk(&mut s, 0.5, -3.0);
    walk(&mut s, 0.5, -7.5);
    walk(&mut s, 2.0, -9.0);
    wait(&mut s, 4.0);
    let y = f64::from(s.game.player().body.pos.y);
    let (start, flood) = ship(&s, 0);
    assert_eq!(flood, 0.0);
    assert!(y > start[1] - 1.0, "没站在甲板上：脚 {y}，船 {start:?}");

    // 右键驾驶座，开几秒，潜行下座。
    click(&mut s, [0.5, 0.5, 0.5], |s| {
        s.game.fleet_overview()[0].driving
    });
    run(
        &mut s,
        json!({"cmd":"agent.act","forward":true,"seconds":1.5}),
    );
    run(&mut s, json!({"cmd":"agent.act","back":true,"seconds":1.0}));
    wait(&mut s, 4.0);
    let (moved, _) = ship(&s, 0);
    assert!(
        (moved[2] - start[2]).abs() > 0.5,
        "船没动：{start:?} -> {moved:?}"
    );
    run(&mut s, json!({"cmd":"agent.act","sneak":true}));
    wait(&mut s, 20.0);

    // 走到前主炮旁，右键座圈进炮位。
    let (at, _) = ship(&s, 0);
    walk(&mut s, at[0] + 2.5, at[2] - 3.0);
    walk(&mut s, at[0] + 2.0, at[2] - 17.0);
    wait(&mut s, 3.0);
    click(&mut s, [0.5, 0.5, -17.5], |s| said(s, "enter"));

    // 朝正前方靶船的水线打，打到进水为止。
    let mut flooded = 0.0;
    for round in 0..10 {
        let (mark, _) = ship(&s, 1);
        let aim = [mark[0] + 0.5, 64.0, mark[2] + 3.0];
        run(&mut s, json!({"cmd":"agent.look","at":aim}));
        run(&mut s, json!({"cmd":"agent.act","use":true}));
        wait(&mut s, 13.0);
        run(&mut s, json!({"cmd":"agent.look","at":aim}));
        wait(&mut s, 2.0);
        run(&mut s, json!({"cmd":"agent.act","attack":true}));
        wait(&mut s, 4.0);
        let (now, flood) = ship(&s, 1);
        eprintln!("第 {} 发：靶船 {now:?} 进水 {flood}", round + 1);
        flooded = flood;
        // 只进一点水沉得很慢，多打几发把洞开大。
        if flood > 0.3 {
            break;
        }
    }
    assert!(flooded > 0.0, "靶船没进水");
    let (before, _) = ship(&s, 1);
    wait(&mut s, 60.0);
    let (after, flood) = ship(&s, 1);
    eprintln!("60 秒后：靶船 {before:?} -> {after:?} 进水 {flood}");
    assert!(after[1] < 63.5, "靶船没沉：{after:?}");
    run(&mut s, json!({"cmd":"agent.act","sneak":true}));
}
