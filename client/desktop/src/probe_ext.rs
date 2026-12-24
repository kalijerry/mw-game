//! 桌面端探针扩展组合接线：经 `CompositeExtension` 挂载 `agent.*`、`audio.*`、`oracle.*`。
//!
//! 将三套互不重叠前缀的扩展组装与 `endpoint.json` 的 `profile` 字段透传集中于此，
//! 保持 `probe.rs` 精简在 295 行以内。

use mw_playtest::{CMD_PREFIX_AGENT, CMD_PREFIX_AUDIO, CMD_PREFIX_ORACLE};
use mw_telemetry::control::{CompositeExtension, Extension};
use mw_telemetry::probe::Probe;
use mw_telemetry::Telemetry;
use std::path::Path;
use std::sync::Arc;

fn register_control(
    composite: &mut CompositeExtension,
    agent: Option<Arc<dyn Extension>>,
    audio: Option<Arc<dyn Extension>>,
    oracle: Option<Arc<dyn Extension>>,
) -> Result<(), String> {
    if let Some(ext) = agent {
        composite.register(CMD_PREFIX_AGENT, ext)?;
    }
    if let Some(ext) = audio {
        composite.register(CMD_PREFIX_AUDIO, ext)?;
    }
    if let Some(ext) = oracle {
        composite.register(CMD_PREFIX_ORACLE, ext)?;
    }
    Ok(())
}

/// 组合可选的 `agent.*`、`audio.*`、`oracle.*` 三套独立前缀扩展。
///
/// 若三者皆为空，返回 `Ok(None)`（保持纯只读探针边界）；任意前缀重叠或工具越界
/// 会由 [`CompositeExtension::register`] 显式报错。
#[cfg(test)]
pub fn build_composite(
    agent: Option<Arc<dyn Extension>>,
    audio: Option<Arc<dyn Extension>>,
    oracle: Option<Arc<dyn Extension>>,
) -> Result<Option<Arc<dyn Extension>>, String> {
    if agent.is_none() && audio.is_none() && oracle.is_none() {
        return Ok(None);
    }
    let mut composite = CompositeExtension::new();
    register_control(&mut composite, agent, audio, oracle)?;
    Ok(Some(Arc::new(composite)))
}

/// 启动桌面探针：挂载 `netsim.*` 弱网模拟控制，启用代理模式时另挂载三套扩展与 `profile` 字段。
pub fn start_probe(hub: Telemetry, port: u16, dir: &Path) -> std::io::Result<Probe> {
    let agent_ext = crate::agent::extension();
    let control = agent_ext.is_some();
    let mut composite = CompositeExtension::new();
    composite
        .register(
            crate::probe::CMD_PREFIX_BUNDLE,
            crate::probe::bundle_extension(),
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    composite
        .register(
            crate::probe::CMD_PREFIX_NETSIM,
            crate::probe::netsim_extension(),
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let profile = if control {
        let active = crate::agent::profile::active_profile();
        let audio_ext = crate::agent::audio_feed::AudioFeedExt::extension();
        let oracle_ext = crate::agent::oracle::extension();
        register_control(&mut composite, agent_ext, Some(audio_ext), Some(oracle_ext))
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        Some(active.as_str())
    } else {
        None
    };
    let ext = Some(Arc::new(composite) as Arc<dyn Extension>);
    let probe = Probe::start_with_profile(hub, port, dir, ext, "desktop", control, profile)?;
    if control {
        register_endpoint_token(dir);
    }
    Ok(probe)
}

/// 读取刚写出的 `endpoint.json` 令牌并登记至旁路预言机脱敏表，避免令牌泄漏到证据包。
fn register_endpoint_token(dir: &Path) {
    if let Ok(ep) = mw_telemetry::client::discover_at(dir) {
        crate::agent::oracle::register_probe_token(ep.token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_playtest::{CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES};
    use serde_json::{json, Value};

    struct StubExt {
        tools: Value,
        reply: Value,
    }

    impl Extension for StubExt {
        fn tools(&self) -> Value {
            self.tools.clone()
        }

        fn handle(&self, _req: &Value) -> Option<Value> {
            Some(self.reply.clone())
        }
    }

    #[test]
    fn builds_composite_with_three_non_overlapping_prefixes() {
        let agent = Arc::new(StubExt {
            tools: json!([{"name": "agent.state"}]),
            reply: json!({"ok": true, "from": "agent"}),
        });
        let audio = Arc::new(StubExt {
            tools: json!([{"name": CMD_AUDIO_CUES}, {"name": CMD_AUDIO_ANOMALIES}]),
            reply: json!({"ok": true, "from": "audio"}),
        });
        let oracle = Arc::new(StubExt {
            tools: json!([{"name": "oracle.status"}]),
            reply: json!({"ok": true, "from": "oracle"}),
        });

        let ext = build_composite(Some(agent), Some(audio), Some(oracle))
            .expect("三套互不重叠前缀应可组合")
            .expect("应返回组合扩展");
        assert_eq!(ext.tools().as_array().unwrap().len(), 4);
        assert_eq!(
            ext.handle(&json!({"cmd": "agent.state"})).unwrap()["from"],
            "agent"
        );
        assert_eq!(
            ext.handle(&json!({"cmd": CMD_AUDIO_CUES})).unwrap()["from"],
            "audio"
        );
        assert_eq!(
            ext.handle(&json!({"cmd": "oracle.status"})).unwrap()["from"],
            "oracle"
        );
        assert!(ext.handle(&json!({"cmd": "unknown.cmd"})).is_none());
    }

    #[test]
    fn returns_none_when_all_extensions_absent() {
        assert!(build_composite(None, None, None).unwrap().is_none());
    }

    #[test]
    fn rejects_tool_outside_registered_prefix() {
        let bad = Arc::new(StubExt {
            tools: json!([{"name": "oracle.leak"}]),
            reply: json!({"ok": true}),
        });
        assert!(build_composite(Some(bad), None, None).is_err());
    }
}
