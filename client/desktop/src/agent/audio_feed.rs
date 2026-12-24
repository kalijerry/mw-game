//! 音频旁路探针扩展（命令前缀 `audio.*`）。
//!
//! - `audio.cues`：归 `player` 角色可见，仅暴露相对方位、距离分档、频道、音效键、
//!   有效音量与静音/遮挡/丢弃标记，不含精确世界坐标或资源路径。
//! - `audio.anomalies`：仅归 `oracle` 角色可见，输出持续静音、丢弃激增、缺键与重复削波异常。

use crate::sfx::tap::{self, TapHandle, DEFAULT_ANOMALY_CAPACITY, DEFAULT_CAPACITY};
use mw_playtest::{CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES};
use mw_telemetry::control::Extension;
use serde_json::{json, Value};
use std::sync::Arc;

/// 独立的 `audio.*` 探针扩展实现，经 `probe_ext` 注册到 `CompositeExtension`。
pub struct AudioFeedExt {
    tap: Option<TapHandle>,
}

impl AudioFeedExt {
    /// 绑定指定采集句柄创建扩展（供单元测试隔离使用）。
    #[cfg(test)]
    pub fn new(tap: TapHandle) -> Self {
        Self { tap: Some(tap) }
    }

    /// 创建读取进程级旁路采集句柄的扩展实例。
    pub fn from_global() -> Self {
        Self { tap: None }
    }

    /// 返回可注册到 `CompositeExtension` 的 `Arc<dyn Extension>`。
    pub fn extension() -> Arc<dyn Extension> {
        Arc::new(Self::from_global())
    }

    fn resolve_tap(&self) -> Option<TapHandle> {
        self.tap.clone().or_else(tap::global_if_active)
    }

    fn handle_cues(&self, req: &Value) -> Value {
        let since = req.get("since").and_then(Value::as_u64).unwrap_or(0);
        let limit = req
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_CAPACITY as u64)
            .clamp(1, DEFAULT_CAPACITY as u64) as usize;
        let (next_seq, cues) = self
            .resolve_tap()
            .map(|t| t.cues_since(since, limit))
            .unwrap_or((0, Vec::new()));
        json!({
            "ok": true,
            "role": "player",
            "next_seq": next_seq,
            "cues": cues,
        })
    }

    fn handle_anomalies(&self, req: &Value) -> Value {
        let since = req.get("since").and_then(Value::as_u64).unwrap_or(0);
        let limit = req
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_ANOMALY_CAPACITY as u64)
            .clamp(1, DEFAULT_ANOMALY_CAPACITY as u64) as usize;
        let (next_seq, summary, items) = self
            .resolve_tap()
            .map(|t| t.anomalies_since(since, limit))
            .unwrap_or_else(|| (0, tap::TapBuffer::new(1).summary_json(), Vec::new()));
        json!({
            "ok": true,
            "role": "oracle",
            "next_seq": next_seq,
            "summary": summary,
            "anomalies": items,
        })
    }
}

/// 返回 `audio.*` 扩展工具描述数组。
pub fn tools_json() -> Value {
    Value::Array(vec![
        json!({
            "name": CMD_AUDIO_CUES,
            "title": "读取相对方位音效线索",
            "description": "归 player 角色可见：返回 seq >= since 的相对方位、距离分档、频道、音效键、有效音量及静音/遮挡/丢弃标记，不含世界坐标。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "since": {"type": "integer", "minimum": 0},
                    "limit": {"type": "integer", "minimum": 1, "maximum": DEFAULT_CAPACITY}
                }
            },
            "readOnly": true
        }),
        json!({
            "name": CMD_AUDIO_ANOMALIES,
            "title": "读取音频异常摘要",
            "description": "仅归 oracle 角色可见：返回持续静音、丢弃激增、缺键与重复削波异常及统计摘要。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "since": {"type": "integer", "minimum": 0},
                    "limit": {"type": "integer", "minimum": 1, "maximum": DEFAULT_ANOMALY_CAPACITY}
                }
            },
            "readOnly": true
        }),
    ])
}

impl Extension for AudioFeedExt {
    fn tools(&self) -> Value {
        tools_json()
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req.get("cmd").and_then(Value::as_str)?;
        match cmd {
            CMD_AUDIO_CUES => Some(self.handle_cues(req)),
            CMD_AUDIO_ANOMALIES => Some(self.handle_anomalies(req)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfx::tap::{
        azimuth_deg_from_space, distance_band_from_space, AudioContext, TapBackend,
        DROP_BURST_THRESHOLD, REPEAT_CLIP_THRESHOLD, SUSTAINED_SILENCE_MS,
    };
    use mw_audio::{Backend, Channel, Cue, Mixer, Play, Sound, SoundTable, Space};
    use mw_playtest::{command_owner_role, AudioDistanceBand, McpRole, CMD_PREFIX_AUDIO};
    use mw_telemetry::control::CompositeExtension;

    #[derive(Default)]
    struct Sink(usize);
    impl Backend for Sink {
        fn play(&mut self, _: &Play) {
            self.0 += 1;
        }
    }

    fn sample_play(
        key: &str,
        file: Option<&str>,
        volume: f32,
        dir: [f32; 3],
        distance: f32,
    ) -> Play {
        Play {
            sound: Some(Sound::Bell),
            id: format!("base:{key}"),
            key: key.to_string(),
            channel: Channel::Blocks,
            file: file.map(str::to_string),
            at: Some([1234.0, 64.0, -9876.0]),
            volume,
            pitch: 1.0,
            space: Space {
                positioned: true,
                dir,
                distance,
                room: true,
                ..Space::default()
            },
        }
    }

    #[test]
    fn composite_registers_audio_prefix_and_matches_roles() {
        assert_eq!(command_owner_role(CMD_AUDIO_CUES), Some(McpRole::Player));
        assert_eq!(
            command_owner_role(CMD_AUDIO_ANOMALIES),
            Some(McpRole::Oracle)
        );
        let ext = AudioFeedExt::new(TapHandle::new(16));
        let composite = CompositeExtension::new()
            .with_extension(CMD_PREFIX_AUDIO, Arc::new(ext))
            .expect("audio.* 前缀应可独立注册");
        assert_eq!(composite.prefixes(), vec![CMD_PREFIX_AUDIO]);
        assert_eq!(composite.tools().as_array().unwrap().len(), 2);
        assert!(composite.handle(&json!({"cmd": "agent.state"})).is_none());
        assert!(composite.handle(&json!({"cmd": "audio.unknown"})).is_none());
    }

    #[test]
    fn passthrough_forwards_plays_without_recording() {
        let mut backend = TapBackend::passthrough(Sink::default());
        let p = sample_play("step.stone", Some("step.wav"), 0.5, [0.0, 0.0, 1.0], 2.0);
        backend.play(&p);
        assert_eq!(backend.take_notice(), None);
        // 未挂载采集句柄时返回空线索列表。
        let ext = AudioFeedExt::from_global();
        let res = ext.handle(&json!({"cmd": CMD_AUDIO_CUES})).unwrap();
        assert_eq!(res["ok"], true);
        if !crate::agent::active() {
            assert_eq!(res["cues"].as_array().unwrap().len(), 0);
        }
    }

    #[test]
    fn cues_redact_world_coords_and_report_spatial_fields() {
        let tap = TapHandle::new(4);
        let mut backend = TapBackend::new(Sink::default(), tap.clone());
        let right = sample_play("bell", Some("bell.wav"), 0.7, [1.0, 0.0, 0.0], 12.0);
        let left = sample_play("horn", Some("horn.wav"), 0.4, [-1.0, 0.0, 0.0], 30.0);
        backend.play(&right);
        backend.play(&left);

        assert!((azimuth_deg_from_space(&right.space) - 90.0).abs() < 1e-3);
        assert_eq!(
            distance_band_from_space(&right.space),
            AudioDistanceBand::Mid
        );
        assert_eq!(
            distance_band_from_space(&left.space),
            AudioDistanceBand::Far
        );

        let ext = AudioFeedExt::new(tap);
        let res = ext
            .handle(&json!({"cmd": CMD_AUDIO_CUES, "since": 0, "limit": 1}))
            .unwrap();
        assert_eq!(res["role"], "player");
        assert_eq!(res["next_seq"], 2);
        let cue = &res["cues"][0];
        assert_eq!(cue["cue_id"], "bell");
        assert_eq!(cue["channel"], "sfx");
        assert_eq!(cue["distance_band"], "mid");
        assert_eq!(cue["occluded"], true);
        assert_eq!(cue["dropped"], false);
        assert!(
            cue.get("at").is_none() && cue.get("file").is_none() && cue.get("anomalies").is_none()
        );

        let page2 = ext
            .handle(&json!({"cmd": CMD_AUDIO_CUES, "since": 1}))
            .unwrap();
        assert_eq!(page2["cues"].as_array().unwrap().len(), 1);
        assert_eq!(page2["cues"][0]["cue_id"], "horn");
    }

    #[test]
    fn detects_missing_key_repeat_clip_drop_burst_and_silence() {
        let tap = TapHandle::new(64);
        let mixer = Mixer::new(SoundTable::default());
        for _ in 0..REPEAT_CLIP_THRESHOLD {
            tap.record_play(&sample_play("blast.near", None, 1.0, [0.0, 0.0, 1.0], 3.0));
        }
        for _ in 0..DROP_BURST_THRESHOLD {
            tap.record_dropped(&mixer, Cue::new(Sound::Bell).at([1.0, 2.0, 3.0]));
        }
        tap.set_context(AudioContext::ActiveExpected);
        tap.advance_ms(SUSTAINED_SILENCE_MS as u32, &mixer);

        let ext = AudioFeedExt::new(tap);
        let res = ext.handle(&json!({"cmd": CMD_AUDIO_ANOMALIES})).unwrap();
        assert_eq!(res["ok"], true);
        assert_eq!(res["role"], "oracle");
        let codes: Vec<&str> = res["anomalies"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a["code"].as_str())
            .collect();
        assert!(codes.contains(&"missing_key"), "codes={codes:?}");
        assert!(codes.contains(&"repeat_clip"), "codes={codes:?}");
        assert!(codes.contains(&"drop_burst"), "codes={codes:?}");
        assert!(codes.contains(&"sustained_silence"), "codes={codes:?}");
        assert_eq!(res["summary"]["audio_context"], "active_expected");
        assert_eq!(res["summary"]["expected_silent_ms"], SUSTAINED_SILENCE_MS);
        assert_eq!(res["summary"]["total_missing_keys"], REPEAT_CLIP_THRESHOLD);
        assert_eq!(res["summary"]["total_dropped"], DROP_BURST_THRESHOLD);
    }
}
