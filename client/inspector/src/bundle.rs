//! `.mwbundle` 现场快照包视图状态与 `mw-diag/1` 导出。

use crate::chunks::Chunks;
use crate::live::Live;
use crate::ops::Ops;
use mw_optrace::bundle::{report, SnapshotBundle};
use mw_optrace::text::{Header, Limits, Redactor};
use mw_optrace::Query;
use mw_telemetry::trace::Capture as TraceCapture;
use mw_trace_model::Timeline;

/// 快照包页面内的子标签页。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BundleTab {
    #[default]
    Overview,
    Ops,
    Timeline,
    Keys,
    Messages,
    Logs,
    Settings,
    Chunks,
}

/// 已解包的 `.mwbundle` 状态。
pub struct BundleData {
    pub bundle: SnapshotBundle,
    pub timeline: Option<Timeline>,
    pub timeline_err: Option<String>,
    pub ops: Option<Ops>,
    pub ops_err: Option<String>,
    pub chunks: Option<Chunks>,
    pub chunks_err: Option<String>,
    pub tab: BundleTab,
    pub clip: Live,
    pub want_open_timeline: bool,
}

impl BundleData {
    /// 解码内嵌的时间线、操作记录与区块诊断；任意一节损坏只记错误提示，不崩整个窗口。
    pub fn from_bundle(bundle: SnapshotBundle) -> Self {
        let (timeline, timeline_err) = if bundle.trace_bytes.is_empty() {
            (None, None)
        } else {
            match TraceCapture::decode(&bundle.trace_bytes) {
                Ok(cap) => (Some(Timeline::new(cap)), None),
                Err(e) => (None, Some(format!("内嵌时间线损坏：{e}"))),
            }
        };
        let (ops, ops_err) = if bundle.ops_bytes.is_empty() {
            (None, None)
        } else {
            match mw_optrace::decode(&bundle.ops_bytes) {
                Ok(cap) => (Some(Ops::new(cap)), None),
                Err(e) => (None, Some(format!("内嵌操作记录损坏：{e}"))),
            }
        };
        let (chunks, chunks_err) = if bundle.chunks_bytes.is_empty() {
            (None, None)
        } else {
            match mw_optrace::chunks::decode(&bundle.chunks_bytes) {
                Ok(cap) => (Some(Chunks::new(cap)), None),
                Err(e) => (None, Some(format!("内嵌区块记录损坏：{e}"))),
            }
        };
        Self {
            bundle,
            timeline,
            timeline_err,
            ops,
            ops_err,
            chunks,
            chunks_err,
            tab: BundleTab::Overview,
            clip: Live::default(),
            want_open_timeline: false,
        }
    }

    /// 复制 `mw-diag/1` 文本给 AI。
    pub fn copy(&mut self) {
        self.clip.update(text(&self.bundle, &[]));
        self.clip.copy();
    }
}

/// 让运行中的游戏把最近 60 秒打包成 `.mwbundle` 并打开。
pub fn grab(state: &mut crate::state::State) -> Result<(), String> {
    let path = crate::source::grab_bundle(state.bundle_include_save, state.bundle_include_mem)?;
    state.files = crate::source::recent();
    state.open(&path)
}

/// 从当前打开的快照包切换到完整时间线泳道视图。
pub fn open_timeline(state: &mut crate::state::State) {
    let Some(bundle) = state.bundle.take() else {
        return;
    };
    if let Some(time) = bundle.timeline {
        let title = format!("{}（时间线）", state.title);
        state.show_timeline(title, time);
    } else {
        state.bundle = Some(bundle);
    }
}

/// 生成供 `--text` 和“复制给 AI”使用的 `mw-diag/1` 文本。
pub fn text(bundle: &SnapshotBundle, filters: &[String]) -> Result<String, String> {
    let mut query = Query::default();
    for f in filters {
        let (k, v) = f
            .split_once('=')
            .ok_or("筛选写成 键=值，如 result=refused")?;
        query.filters.push((k.to_owned(), v.to_owned()));
    }
    let header = Header {
        remote: bundle.meta.remote,
        ..Header::default()
    };
    let redactor = Redactor::local(Vec::new());
    Ok(report(bundle, header, &query, &redactor).render(&Limits::default(), &redactor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_optrace::bundle::{decode, encode, BundleMeta, KeySample, LogSample, MsgDir, MsgHeader};

    #[test]
    fn loads_bundle_and_exports_diag_without_crashing_on_corrupt_sub_sections() {
        let mut bundle = SnapshotBundle {
            meta: BundleMeta {
                build: "0.2.0".into(),
                os: "macos".into(),
                arch: "aarch64".into(),
                gpu: "TestGPU".into(),
                remote: true,
                start_unix_ms: 1_798_066_800_000,
                span_us: 60_000_000,
            },
            keys: vec![KeySample {
                t_us: 1000,
                key: "KeyW".into(),
                down: true,
                repeat: false,
            }],
            messages: vec![MsgHeader {
                t_us: 2000,
                dir: MsgDir::Rx,
                kind: "chunk_update".into(),
                bytes: 512,
                ok: true,
            }],
            logs: vec![LogSample {
                t_us: 3000,
                level: "info".into(),
                target: "probe".into(),
                message: "ready".into(),
            }],
            trace_bytes: b"bad-trace".to_vec(),
            ops_bytes: b"bad-ops".to_vec(),
            redacted: true,
            ..Default::default()
        };
        bundle.redact(&Redactor::default());
        let decoded = decode(&encode(&bundle)).unwrap();
        let data = BundleData::from_bundle(decoded);
        assert!(data.timeline.is_none());
        assert!(data.timeline_err.is_some());
        assert!(data.ops.is_none());
        assert!(data.ops_err.is_some());
        let out = text(&data.bundle, &[]).unwrap();
        assert!(out.starts_with("mw-diag/1 "));
        assert!(out.contains("== keys =="));
        assert!(out.contains("== net_headers =="));
        assert!(out.contains("== logs =="));
    }
}
