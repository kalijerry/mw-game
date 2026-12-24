//! `.mwbundle` 现场快照包界面：概览、操作列表、时间线摘要、按键、消息头、日志、设置与区块。

use crate::bundle::{BundleData, BundleTab};
use crate::{chunks_view, ops_view, theme};
use egui::{Grid, RichText, ScrollArea, Ui};

fn fmt_sec(us: u64) -> String {
    format!("{:.2}s", us as f64 / 1e6)
}

fn tabs(ui: &mut Ui, data: &mut BundleData) {
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in [
            (BundleTab::Overview, "概览"),
            (BundleTab::Ops, "操作"),
            (BundleTab::Timeline, "时间线"),
            (BundleTab::Keys, "按键"),
            (BundleTab::Messages, "消息头"),
            (BundleTab::Logs, "日志"),
            (BundleTab::Settings, "设置"),
            (BundleTab::Chunks, "区块"),
        ] {
            ui.selectable_value(&mut data.tab, tab, label);
        }
        ui.separator();
        if ui.button("复制文本给 AI").clicked() {
            data.copy();
        }
        match &data.clip.copied {
            Some(Ok(())) => ui.weak("已复制"),
            Some(Err(e)) => ui.weak(format!("复制不了（{e}），改用 --text")),
            None => ui.weak(""),
        };
    });
}

fn overview(ui: &mut Ui, data: &mut BundleData) {
    let b = &data.bundle;
    let m = &b.meta;
    Grid::new("bundle_overview").striped(true).show(ui, |ui| {
        let mode = if m.remote {
            "联机（远端）"
        } else {
            "本地"
        };
        let redacted = if b.redacted {
            "已脱敏"
        } else {
            "未标记脱敏"
        };
        for (k, v) in [
            ("版本", m.build.as_str()),
            ("系统", &format!("{} ({})", m.os, m.arch)),
            ("显卡", m.gpu.as_str()),
            ("模式", mode),
            ("覆盖时长", &fmt_sec(m.span_us)),
            ("脱敏状态", redacted),
            ("按键记录", &b.keys.len().to_string()),
            ("收发消息头", &b.messages.len().to_string()),
            ("日志条数", &b.logs.len().to_string()),
            ("设置项", &b.settings.len().to_string()),
            (
                "时间线字节",
                &format!("{} KiB", b.trace_bytes.len().div_ceil(1024)),
            ),
            (
                "操作字节",
                &format!("{} KiB", b.ops_bytes.len().div_ceil(1024)),
            ),
            (
                "区块字节",
                &format!("{} KiB", b.chunks_bytes.len().div_ceil(1024)),
            ),
            (
                "存档切片附件",
                b.save_slice.as_ref().map_or("关闭（默认）", |s| {
                    if s.is_empty() {
                        "空"
                    } else {
                        "已包含"
                    }
                }),
            ),
            (
                "内存转储附件",
                b.mem_dump.as_ref().map_or("关闭（默认）", |s| {
                    if s.is_empty() {
                        "空"
                    } else {
                        "已包含"
                    }
                }),
            ),
        ] {
            ui.label(RichText::new(k).color(theme::TEXT_SECONDARY));
            ui.label(v);
            ui.end_row();
        }
    });
    for err in [&data.timeline_err, &data.ops_err, &data.chunks_err]
        .into_iter()
        .flatten()
    {
        ui.colored_label(theme::DANGER, err);
    }
    if data.timeline.is_some() && ui.button("打开完整时间线泳道").clicked() {
        data.want_open_timeline = true;
    }
}

fn timeline_summary(ui: &mut Ui, data: &mut BundleData) {
    if let Some(err) = &data.timeline_err {
        ui.colored_label(theme::DANGER, err);
        return;
    }
    let Some(time) = &data.timeline else {
        ui.weak("这份快照包里没有时间线录制。");
        return;
    };
    ui.horizontal(|ui| {
        ui.label(format!(
            "帧数 {} · 泳道 {} · 打点位置 {}",
            time.frames.len(),
            time.lanes.len(),
            time.sites.len()
        ));
        if ui.button("在时间线视图中打开").clicked() {
            data.want_open_timeline = true;
        }
    });
    ui.separator();
    ScrollArea::vertical().show(ui, |ui| {
        Grid::new("bundle_frames").striped(true).show(ui, |ui| {
            for head in ["帧号", "时刻", "耗时", "空闲"] {
                ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
            }
            ui.end_row();
            for i in time.slowest(40) {
                let f = &time.frames[i];
                ui.label(f.number.to_string());
                ui.label(fmt_sec(f.start.saturating_sub(time.start) / 1000));
                ui.label(format!(
                    "{:.2} ms",
                    f.end.saturating_sub(f.start) as f64 / 1e6
                ));
                ui.label(format!("{:.2} ms", f.idle as f64 / 1e6));
                ui.end_row();
            }
        });
    });
}

fn keys_view(ui: &mut Ui, data: &BundleData) {
    if data.bundle.keys.is_empty() {
        ui.weak("这份快照包里没有按键记录。");
        return;
    }
    ScrollArea::vertical().show(ui, |ui| {
        Grid::new("bundle_keys").striped(true).show(ui, |ui| {
            for head in ["时刻", "按键", "动作", "重复"] {
                ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
            }
            ui.end_row();
            for k in data.bundle.keys.iter().rev().take(500) {
                ui.label(fmt_sec(k.t_us));
                ui.monospace(&k.key);
                ui.label(if k.down { "按下" } else { "松开" });
                ui.label(if k.repeat { "是" } else { "" });
                ui.end_row();
            }
        });
    });
}

fn messages_view(ui: &mut Ui, data: &BundleData) {
    if data.bundle.messages.is_empty() {
        ui.weak("这份快照包里没有收发消息头。");
        return;
    }
    ScrollArea::vertical().show(ui, |ui| {
        Grid::new("bundle_msgs").striped(true).show(ui, |ui| {
            for head in ["时刻", "方向", "类型", "字节", "结果"] {
                ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
            }
            ui.end_row();
            for m in data.bundle.messages.iter().rev().take(500) {
                ui.label(fmt_sec(m.t_us));
                ui.label(m.dir.as_str());
                ui.monospace(&m.kind);
                ui.label(m.bytes.to_string());
                let res = RichText::new(if m.ok { "ok" } else { "err" });
                ui.label(if m.ok { res } else { res.color(theme::DANGER) });
                ui.end_row();
            }
        });
    });
}

fn logs_view(ui: &mut Ui, data: &BundleData) {
    if data.bundle.logs.is_empty() {
        ui.weak("这份快照包里没有日志。");
        return;
    }
    ScrollArea::vertical().show(ui, |ui| {
        Grid::new("bundle_logs").striped(true).show(ui, |ui| {
            for head in ["时刻", "级别", "模块", "内容"] {
                ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
            }
            ui.end_row();
            for l in data.bundle.logs.iter().rev().take(500) {
                ui.label(fmt_sec(l.t_us));
                let lv = RichText::new(&l.level);
                ui.label(if l.level.eq_ignore_ascii_case("error") {
                    lv.color(theme::DANGER)
                } else {
                    lv
                });
                ui.monospace(&l.target);
                ui.label(&l.message);
                ui.end_row();
            }
        });
    });
}

fn settings_view(ui: &mut Ui, data: &BundleData) {
    if data.bundle.settings.is_empty() {
        ui.weak("这份快照包里没有设置项。");
        return;
    }
    ScrollArea::vertical().show(ui, |ui| {
        Grid::new("bundle_settings").striped(true).show(ui, |ui| {
            for head in ["键", "值"] {
                ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
            }
            ui.end_row();
            for (k, v) in &data.bundle.settings {
                ui.monospace(k);
                ui.monospace(v);
                ui.end_row();
            }
        });
    });
}

/// 渲染现场快照包页面。
pub fn show(ui: &mut Ui, data: &mut BundleData) {
    tabs(ui, data);
    ui.separator();
    match data.tab {
        BundleTab::Overview => overview(ui, data),
        BundleTab::Ops => match &mut data.ops {
            Some(ops) => ops_view::show(ui, ops),
            None => {
                if let Some(err) = &data.ops_err {
                    ui.colored_label(theme::DANGER, err);
                } else {
                    ui.weak("这份快照包里没有操作记录。");
                }
            }
        },
        BundleTab::Timeline => timeline_summary(ui, data),
        BundleTab::Keys => keys_view(ui, data),
        BundleTab::Messages => messages_view(ui, data),
        BundleTab::Logs => logs_view(ui, data),
        BundleTab::Settings => settings_view(ui, data),
        BundleTab::Chunks => match &mut data.chunks {
            Some(chunks) => chunks_view::show(ui, chunks),
            None => {
                if let Some(err) = &data.chunks_err {
                    ui.colored_label(theme::DANGER, err);
                } else {
                    ui.weak("这份快照包里没有区块诊断。");
                }
            }
        },
    }
}
