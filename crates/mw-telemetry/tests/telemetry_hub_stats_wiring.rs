//! `mw-telemetry` 的 `hub`、`stats`、`analyze`、`logs`、`snapshot_text`、`control` 接线集成测试。

use mw_telemetry::analyze::{breakdown, breakdown_rows, default_threshold_us, diagnose, hitches};
use mw_telemetry::logs::LogRing;
use mw_telemetry::probe::{handle, handle_with, report};
use mw_telemetry::stats::{percentile, FrameStats};
use mw_telemetry::{
    snapshot_text, CompositeExtension, Extension, Frame, GpuInfo, Level, Mailbox, Telemetry,
};
use serde_json::{json, Value};
use std::sync::Arc;

struct StaticExt {
    name: &'static str,
    tag: &'static str,
}

impl Extension for StaticExt {
    fn tools(&self) -> Value {
        json!([{"name": self.name, "title": self.tag, "description": self.tag, "inputSchema": {"type": "object"}, "readOnly": true}])
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req.get("cmd").and_then(Value::as_str)?;
        (cmd == self.name).then(|| json!({"ok": true, "ext": self.tag}))
    }
}

fn format_diag_summary(hub: &Telemetry) -> String {
    let s = hub.stats(0);
    let logs = hub.recent_logs(16).len();
    let gpu = hub.gauge_value("gpu.frame_ms").unwrap_or(-1.0);
    format!(
        "frames={} avg_ms={:.1} logs={logs} gpu={gpu:.1}",
        s.count, s.avg_ms
    )
}

fn format_diag_second(_hub: &Telemetry) -> String {
    "should-not-override".to_string()
}

#[test]
fn hub_frame_cap_clone_sharing_and_metrics() {
    let hub = Telemetry::new(4, 3);
    let peer = hub.clone();
    // frame_cap 最小被夹取到 16。
    for i in 1..=20u64 {
        hub.record_frame(i * 1_000, &[("sim", i * 100), ("render", 500)]);
    }
    assert_eq!(peer.recent_dt(0).len(), 16);
    assert_eq!(peer.recent_dt(3), vec![18_000, 19_000, 20_000]);
    let idx: Vec<u64> = peer.recent_frames(4).iter().map(|f| f.index).collect();
    assert_eq!(idx, vec![17, 18, 19, 20]);

    hub.add_span("sim", 250);
    hub.add_span("sim", 150);
    hub.gauge("gpu.frame_ms", 4.5);
    assert_eq!(peer.gauge_value("gpu.frame_ms"), Some(4.5));
    assert_eq!(peer.gauge_value("missing"), None);
    peer.count("ticks", 5);
    hub.count("ticks", -2);
    hub.set_extra("mode", "a");
    peer.set_extra("mode", "b");
    peer.set_gpu(GpuInfo {
        name: "RefGPU".into(),
        backend: "metal".into(),
        ..Default::default()
    });
    let sys = hub.system();
    assert_eq!(sys.gpu.as_ref().map(|g| g.name.as_str()), Some("RefGPU"));
    assert_eq!(sys.extra.iter().filter(|(k, _)| k == "mode").count(), 1);
    assert_eq!(sys.extra.iter().find(|(k, _)| k == "mode").unwrap().1, "b");

    let counters = handle(&peer, &json!({"cmd": "counters"}));
    assert_eq!(counters["counters"]["ticks"], 3);
    assert_eq!(counters["gauges"]["gpu.frame_ms"], 4.5);
    assert_eq!(counters["frame_count"], 20);

    let spans = handle(&hub, &json!({"cmd": "spans", "last": 4}));
    assert_eq!(spans["window"][0]["span"], "sim");
    let sim = spans["since_start"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["span"] == "sim");
    assert_eq!(sim.unwrap()["calls"], 22);
    let idle = Frame {
        dt_us: 5_000,
        idle_us: 9_000,
        ..Frame::default()
    };
    assert_eq!(idle.busy_us(), 0);
}

#[test]
fn stats_empty_quantiles_and_order_determinism() {
    assert_eq!(FrameStats::from_micros(&[]), FrameStats::default());
    assert_eq!(percentile(&[], 50.0), 0);
    assert_eq!(percentile(&[10, 20, 30], 0.0), 10);
    assert_eq!(percentile(&[10, 20, 30], 100.0), 30);

    let mut forward = vec![10_000u64; 99];
    forward.push(50_000);
    let mut reversed = forward.clone();
    reversed.reverse();

    let s1 = FrameStats::from_micros(&forward);
    let s2 = FrameStats::from_micros(&reversed);
    assert_eq!(s1, s2);
    assert_eq!((s1.count, s1.min_ms, s1.max_ms), (100, 10.0, 50.0));
    assert_eq!((s1.p50_ms, s1.p95_ms, s1.p99_ms), (10.0, 10.0, 10.0));
    assert_eq!(s1.low1_fps, 20.0);
    assert!((s1.avg_ms - 10.4).abs() < 1e-9);
    let j = s1.to_json();
    assert_eq!(j["frames"], 100);
    assert_eq!(j["avg_ms"], 10.4);
    assert_eq!(j["low1_fps"], 20.0);
    assert_eq!(j["max_ms"], 50.0);
}

#[test]
fn analyze_diagnose_branches_and_breakdown_ordering() {
    let hub = Telemetry::new(64, 16);
    assert!(breakdown_rows(&[]).is_empty());
    for _ in 0..10 {
        hub.record_frame(10_000, &[("sim", 4_000)]);
    }
    assert!(diagnose(&hub, 0)[0].contains("至少需要 30 帧"));

    for _ in 10..31 {
        hub.record_frame(20_000, &[("draw", 5_000), ("sim", 2_000)]);
    }
    hub.record_frame(90_000, &[("mesh", 20_000), ("sim", 4_000)]);

    let frames = hub.recent_frames(64);
    assert_eq!(breakdown_rows(&frames)[0].name, "draw");
    assert_eq!(breakdown(&frames)[0]["span"], "draw");
    assert_eq!(default_threshold_us(&frames), 60_000);

    let hit = hitches(&frames, 60_000);
    assert_eq!(hit.len(), 1);
    assert_eq!(hit[0]["worst_span"], "mesh");
    assert_eq!(hit[0]["unaccounted_ms"], 66.0);

    let custom = handle(&hub, &json!({"cmd": "hitches", "threshold_ms": 15.0}));
    assert_eq!(custom["threshold_ms"], 15.0);
    assert_eq!(custom["hitches"].as_array().unwrap().len(), 22);

    let no_gpu = diagnose(&hub, 0).join("\n");
    for needle in [
        "平均帧率低于 55",
        "出现 1 次卡顿",
        "p99 是 p50 的",
        "没有 GPU 耗时数据",
        "超过 40% 的帧时间",
    ] {
        assert!(no_gpu.contains(needle), "missing: {needle} in {no_gpu}");
    }
    hub.gauge("gpu.frame_ms", 2.0);
    assert!(diagnose(&hub, 0).iter().any(|s| s.contains("瓶颈在 CPU")));
    hub.gauge("gpu.frame_ms", 19.0);
    assert!(diagnose(&hub, 0).iter().any(|s| s.contains("瓶颈在显卡")));
}

#[test]
fn logs_ring_parsing_filtering_and_hub_wiring() {
    assert_eq!(Level::parse("WARNING"), Some(Level::Warn));
    assert_eq!(Level::parse("Debug"), Some(Level::Debug));
    assert_eq!(Level::parse("unknown"), None);
    assert_eq!(Level::Warn.name(), "warn");

    let mut tiny = LogRing::new(0);
    for i in 0..4u64 {
        tiny.push(i * 10, Level::Info, "core", &format!("e{i}"));
    }
    assert_eq!(tiny.dropped(), 3);
    assert_eq!(tiny.query(0, Level::Trace, None, 10)[0].seq, 4);

    let mut ring = LogRing::new(4);
    ring.push(1, Level::Debug, "render", "init");
    ring.push(2, Level::Info, "world", "chunk ready");
    ring.push(3, Level::Warn, "net", "chunk retry");
    ring.push(4, Level::Error, "world", "disk error");
    ring.push(5, Level::Info, "world", "saved");
    assert_eq!(ring.dropped(), 1);
    let hit = ring.query(2, Level::Warn, Some("world"), 10);
    assert_eq!(hit.len(), 1);
    assert_eq!(hit[0].seq, 4);
    assert_eq!(hit[0].message, "disk error");
    let q = ring.query(0, Level::Info, Some("chunk"), 10);
    assert_eq!(q.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![2, 3]);

    let hub = Telemetry::new(16, 2);
    hub.log(Level::Info, "sys", "one");
    hub.log(Level::Warn, "sys", "two");
    hub.log(Level::Error, "sys", "three");
    let recent = hub.recent_logs(10);
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].message, "two");
    assert_eq!(recent[1].message, "three");
    let res = handle(&hub, &json!({"cmd": "logs", "contains": "two"}));
    assert_eq!(res["dropped"], 1);
    assert_eq!(res["logs"][0]["seq"], 2);
}

#[test]
fn snapshot_text_registers_once_and_formats_via_probe() {
    let hub = Telemetry::new(16, 8);
    hub.record_frame(10_000, &[("sim", 4_000)]);
    hub.log(Level::Info, "core", "ready");
    hub.gauge("gpu.frame_ms", 3.5);

    let before = handle(&hub, &json!({"cmd": "diag"}));
    assert_eq!(before["ok"], false);
    assert!(before["error"].as_str().is_some_and(|e| !e.is_empty()));

    snapshot_text::provide(format_diag_summary);
    snapshot_text::provide(format_diag_second);
    let after = handle(&hub, &json!({"cmd": "diag"}));
    assert_eq!(after["ok"], true);
    assert_eq!(after["text"], "frames=1 avg_ms=10.0 logs=1 gpu=3.5");
}

#[test]
fn control_routing_reject_paths_and_report_wiring() {
    let hub = Telemetry::new(16, 8);
    hub.record_frame(12_000, &[("sim", 3_000)]);
    hub.count("ops", 9);

    let mb = Mailbox::new();
    assert_eq!(mb.pending(), 0);
    let mut drained = false;
    mb.drain(|_| {
        drained = true;
        json!({"ok": true})
    });
    assert!(!drained);

    let alpha = Arc::new(StaticExt {
        name: "alpha.info",
        tag: "alpha",
    });
    let collide = Arc::new(StaticExt {
        name: "ping",
        tag: "shadow",
    });
    assert!(CompositeExtension::new()
        .with_extension("beta.", alpha.clone())
        .is_err());
    let comp = CompositeExtension::new()
        .with_extension("alpha.", alpha)
        .unwrap()
        .with_extension("ping", collide)
        .unwrap();

    // 内置命令优先于同名扩展命令。
    let ping = handle_with(&hub, &json!({"cmd": "ping"}), Some(&comp));
    assert_eq!(ping["ok"], true);
    assert!(ping.get("ext").is_none());
    assert_eq!(
        handle_with(&hub, &json!({"cmd": "alpha.info"}), Some(&comp)),
        json!({"ok": true, "ext": "alpha"})
    );
    let unknown = handle_with(&hub, &json!({"cmd": "missing"}), Some(&comp));
    assert_eq!(unknown["ok"], false);
    let cmds = unknown["commands"].as_array().unwrap();
    assert!(cmds.iter().any(|c| c == "diag") && cmds.iter().any(|c| c == "alpha.info"));

    let on = handle(
        &hub,
        &json!({"cmd": "hotspots", "enable": true, "sample_every": 4, "reset": true}),
    );
    assert_eq!(on["enabled"], true);
    assert_eq!(on["sample_every"], 4);
    assert_eq!(
        handle(&hub, &json!({"cmd": "hotspots", "enable": false}))["enabled"],
        false
    );
    let rep = report(&hub);
    assert_eq!(rep["ok"], true);
    assert_eq!(rep["counters"]["ops"], 9);
    assert_eq!(
        rep["stats"],
        handle(&hub, &json!({"cmd": "stats"}))["stats"]
    );
}
