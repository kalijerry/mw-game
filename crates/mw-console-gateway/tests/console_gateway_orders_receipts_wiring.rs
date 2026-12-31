//! `mw-console-gateway` 订单板、回执指纹、指令校验接口、监控告警板与网关鉴权接线集成测试。
//! 全部在纯内存与确定性时间参数下运行，不依赖墙钟、线程、文件系统或网络 I/O。

use mw_camera::{Facing, Frame, Scene, Volume};
use mw_console::{Envelope, ParseError, RiskCtx, Role, Scope};
use mw_console_auth::AuthError;
use mw_console_gateway::{
    fingerprint, AlertKind, CameraBoard, CameraHub, CameraInfo, CameraProvider, CameraSample,
    CommandSink, Gateway, GatewayError, OrderBoard, Refusal,
};
use mw_coord::Coord;
use serde_json::{json, Value};
use std::cell::Cell;
use std::sync::Arc;

const FAR_X: Coord = 9_000_000_000_000;
const FAR_Y: Coord = 1_000_000_000_000;
const FAR_Z: Coord = -7_500_000_000_000;

fn sample_at(id: &str, name: &str, pos: [Coord; 3], powered: bool) -> CameraSample {
    let info = CameraInfo {
        id: id.to_owned(),
        name: name.to_owned(),
        pos,
        powered,
    };
    CameraSample {
        info,
        volume: Volume::new(pos, Facing::North, 8),
        last_on_ms: 0,
    }
}

fn order_json(account: u64, device: u32, op: u64, expect: &str, qty: u64) -> String {
    format!(
        r#"{{"account":{account},"device":{device},"op":{op},"scope":{{"team":1,"base":2}},"expect":{expect},"cmd":{{"type":"PlaceOrder","recipe":"gear","qty":{qty},"deadline_ms":null}}}}"#
    )
}

struct MemorySink {
    role: Option<Role>,
    refusal: Option<&'static str>,
}

impl CommandSink for MemorySink {
    fn role(&self, _account: u64, _scope: Scope) -> Option<Role> {
        self.role
    }
    fn apply(&self, env: &Envelope) -> Result<Value, Refusal> {
        if let Some(reason) = self.refusal {
            return Err(Refusal {
                reason: reason.to_owned(),
            });
        }
        Ok(json!({ "op": env.op, "account": env.account }))
    }
}

#[test]
fn gateway_pair_device_isolation_revoke_and_restore_receipt_idempotency() {
    let gw = Gateway::open(None).unwrap();
    let dev_a = gw
        .pair(&gw.issue_code(11, 100).unwrap(), "desk", 200)
        .unwrap();
    let dev_b = gw
        .pair(&gw.issue_code(11, 110).unwrap(), "pad", 210)
        .unwrap();
    let dev_c = gw
        .pair(&gw.issue_code(22, 120).unwrap(), "other", 220)
        .unwrap();
    assert_eq!(gw.authenticate(&dev_a.token, 300), Ok((11, dev_a.device)));
    assert_eq!(gw.authenticate(&dev_b.token, 300), Ok((11, dev_b.device)));
    assert_eq!(gw.authenticate(&dev_c.token, 300), Ok((22, dev_c.device)));
    let unknown = Err(GatewayError::Auth(AuthError::Unknown));
    assert_eq!(gw.authenticate("abc", 300), unknown);
    assert_eq!(gw.authenticate(&"g".repeat(64), 300), unknown);
    gw.revoke(11, dev_a.device).unwrap();
    let revoked = Err(GatewayError::Auth(AuthError::Revoked));
    assert_eq!(gw.authenticate(&dev_a.token, 400), revoked);
    assert_eq!(gw.authenticate(&dev_b.token, 400), Ok((11, dev_b.device)));
    assert_eq!(gw.authenticate(&dev_c.token, 400), Ok((22, dev_c.device)));
    let env = Envelope::from_json(&order_json(11, dev_b.device, 5, "null", 3)).unwrap();
    let hash = fingerprint(&env);
    assert!(gw.restore_command((11, dev_b.device), 5, hash, &json!({"ok": true}), 500));
    assert!(gw.restore_command((11, dev_b.device), 5, hash, &json!({"ok": false}), 600));
}

#[test]
fn gateway_pair_rate_limit_recovers_after_deterministic_advance() {
    let gw = Gateway::open(None).unwrap();
    let mut hit_limit = false;
    let mut retry_after = 0;
    for _ in 0..8 {
        if let Err(GatewayError::RateLimited(ms)) = gw.pair("BADCODE0", "x", 1_000) {
            hit_limit = true;
            retry_after = ms;
            break;
        }
    }
    assert!(hit_limit, "连续失败配对应触发限流");
    assert!(retry_after > 0);

    // 推进到限流窗口之后，配对请求应恢复至鉴权判定而非持续限流。
    let code = gw.issue_code(99, 1_000).unwrap();
    let paired = gw.pair(&code, "ok", 1_000 + retry_after + 10_000).unwrap();
    assert_eq!(paired.account, 99);
}

#[test]
fn command_fingerprint_determinism_parse_refusals_and_sink_defaults() {
    let raw_a = order_json(7, 1, 42, "3", 2);
    let env_a = Envelope::from_json(&raw_a).unwrap();
    let env_roundtrip = Envelope::from_json(&env_a.to_json()).unwrap();
    assert_eq!(fingerprint(&env_a), fingerprint(&env_roundtrip));

    // 修改操作号、设备、数量或期望版本都应得到不同指纹。
    let env_op = Envelope::from_json(&order_json(7, 1, 43, "3", 2)).unwrap();
    let env_dev = Envelope::from_json(&order_json(7, 2, 42, "3", 2)).unwrap();
    let env_qty = Envelope::from_json(&order_json(7, 1, 42, "3", 9)).unwrap();
    let env_ver = Envelope::from_json(&order_json(7, 1, 42, "4", 2)).unwrap();
    assert_ne!(fingerprint(&env_a), fingerprint(&env_op));
    assert_ne!(fingerprint(&env_a), fingerprint(&env_dev));
    assert_ne!(fingerprint(&env_a), fingerprint(&env_qty));
    assert_ne!(fingerprint(&env_a), fingerprint(&env_ver));

    // 未知指令与缺失字段应被解析器明确拒绝。
    let unknown = r#"{"account":7,"device":1,"op":1,"scope":{"team":1,"base":2},"expect":null,"cmd":{"type":"NoSuchOp"}}"#;
    assert!(matches!(
        Envelope::from_json(unknown),
        Err(ParseError::UnknownCommand)
    ));
    let missing = r#"{"account":7,"device":1,"scope":{"team":1,"base":2},"expect":null,"cmd":{"type":"PlaceOrder","recipe":"gear","qty":1,"deadline_ms":null}}"#;
    assert!(matches!(
        Envelope::from_json(missing),
        Err(ParseError::MissingField(_))
    ));

    // 默认 risk_ctx 应为全默认低风险；apply 的拒绝原样返回。
    let sink = MemorySink {
        role: Some(Role::Operate),
        refusal: Some("desk_full"),
    };
    assert_eq!(sink.risk_ctx(&env_a), RiskCtx::default());
    assert_eq!(
        sink.apply(&env_a),
        Err(Refusal {
            reason: "desk_full".to_owned()
        })
    );
}

#[test]
fn order_board_tracks_wanted_in_sorted_order_and_isolates_accounts() {
    let board = OrderBoard::default();
    assert!(board.wanted().is_empty());

    // 未读取过的账户不会因 publish 被加入收集队列。
    board.publish(50, vec![json!({"id": "ignored"})]);
    assert!(board.wanted().is_empty());

    assert_eq!(board.read(50)["pending"], true);
    assert_eq!(board.read(10)["pending"], true);
    assert_eq!(board.read(30)["pending"], true);
    assert_eq!(board.wanted(), vec![10, 30, 50]);

    // 发布空终端列表也会清除 pending 状态，且不影响其他账户。
    board.publish(30, vec![]);
    let view_30 = board.read(30);
    assert!(view_30.get("pending").is_none());
    assert_eq!(view_30["terminals"], json!([]));
    assert_eq!(board.wanted(), vec![10, 50]);
    assert_eq!(board.read(10)["pending"], true);

    board.publish(10, vec![json!({"id": "t1"}), json!({"id": "t2"})]);
    assert_eq!(board.read(10)["terminals"].as_array().unwrap().len(), 2);
    assert_eq!(board.wanted(), vec![50]);
}

#[test]
fn camera_board_preserves_far_64bit_coords_gates_permissions_and_block_names() {
    let board = Arc::new(CameraBoard::default());
    let hub = CameraHub::new(board.clone());
    board.set_block_names(vec!["air".to_owned(), "stone".to_owned()]);
    assert_eq!(board.block_names(), vec!["air", "stone"]);

    let far_pos = [FAR_X, FAR_Y, FAR_Z];
    let min_pos = [Coord::MIN, 64, Coord::MAX];
    let scene_calls = Cell::new(0usize);

    board.publish(
        &hub,
        10,
        &[
            sample_at("far", "远端哨塔", far_pos, true),
            sample_at("edge", "边界哨塔", min_pos, true),
        ],
        |_| 1,
        |_| {
            scene_calls.set(scene_calls.get() + 1);
            Scene::default()
        },
    );
    assert_eq!(scene_calls.get(), 0, "无观众且无告警时不应调用 scene 采样");

    // 默认策略拒绝所有账户。
    assert!(board.cameras(1).is_empty());
    assert!(board.markers(1).is_empty());

    board.set_allowed(|a| a == 1);
    let markers = board.markers(1);
    assert_eq!(markers.len(), 2);
    assert_eq!(markers[0]["x"], json!(FAR_X));
    assert_eq!(markers[0]["z"], json!(FAR_Z));
    assert_eq!(markers[1]["x"], json!(Coord::MIN));
    assert_eq!(markers[1]["z"], json!(Coord::MAX));

    // 移除 far 并切换权限给账户 2。
    board.publish(
        &hub,
        20,
        &[sample_at("edge", "边界哨塔", min_pos, true)],
        |_| 1,
        |_| Scene::default(),
    );
    board.set_allowed(|a| a == 2);
    assert!(board.cameras(1).is_empty());
    assert!(board.lost(1).is_empty());
    assert!(board.alerts(1, 0).is_empty());

    let lost = board.lost(2);
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].pos, far_pos);
    assert_eq!(lost[0].game_ms, 20);
    let alerts = hub.alerts(2, 0);
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].pos, far_pos);
    assert_eq!(alerts[0].kind, AlertKind::Removed);
    assert!(Frame::decode(&alerts[0].frame).is_ok());
}

#[test]
fn camera_board_caps_lost_and_alerts_and_enforces_exact_quiet_period() {
    let board = Arc::new(CameraBoard::default());
    board.set_allowed(|a| a == 5);
    let hub = CameraHub::new(board.clone());

    let all: Vec<CameraSample> = (0..20_i64)
        .map(|i| sample_at(&format!("c{i:02}"), "cam", [i * 10, 64, 0], true))
        .collect();
    board.publish(&hub, 100, &all, |_| 1, |_| Scene::default());

    // 同一刻移除全部 20 台，lost 与 alerts 均只保留上限 16 条，且仅对存活的 16 条渲染画面。
    let scene_calls = Cell::new(0usize);
    board.publish(
        &hub,
        200,
        &[],
        |_| 1,
        |_| {
            scene_calls.set(scene_calls.get() + 1);
            Scene::default()
        },
    );
    assert_eq!(board.lost(5).len(), 16);
    assert_eq!(scene_calls.get(), 16);
    let alerts = hub.alerts(5, 0);
    assert_eq!(alerts.len(), 16);
    assert!(alerts.windows(2).all(|w| w[0].seq < w[1].seq));
    assert!(hub.alerts(5, alerts.last().unwrap().seq).is_empty());

    // 断电静默期精确边界：10_000ms 内抑制，满 10_000ms 再次告警。
    let tick = |t: u64, s: &[CameraSample]| board.publish(&hub, t, s, |_| 1, |_| Scene::default());
    let c00 = sample_at("c00", "cam", [0, 64, 0], true);
    tick(300, std::slice::from_ref(&c00));
    assert!(board.lost(5).iter().all(|l| l.id != "c00"));

    let c_off = sample_at("c00", "cam", [0, 64, 0], false);
    tick(1_000, std::slice::from_ref(&c00));
    tick(1_001, std::slice::from_ref(&c_off));
    let base_seq = hub.alerts(5, 0).last().unwrap().seq;

    tick(5_000, std::slice::from_ref(&c00));
    tick(11_000, std::slice::from_ref(&c_off));
    assert!(
        hub.alerts(5, base_seq).is_empty(),
        "距上次告警 9999ms 仍应抑制"
    );

    tick(11_000, std::slice::from_ref(&c00));
    tick(11_001, std::slice::from_ref(&c_off));
    let after = hub.alerts(5, base_seq);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].kind, AlertKind::PowerLost);
    assert_eq!(after[0].game_ms, 11_001);
}
