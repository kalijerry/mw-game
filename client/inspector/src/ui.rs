//! 窗口的整体布局。

use crate::ops_view;
use crate::state::State;
use crate::{
    alerts_view, bundle, bundle_view, chunks_view, inspect_view, lanes, live, netsim, profile_view,
    source, states, strip, tables, theme,
};
use egui::{CentralPanel, Key, Panel, ScrollArea, Ui};
use std::path::PathBuf;

enum Pick {
    Open(PathBuf),
    Base(PathBuf),
}

fn files(ui: &mut Ui, state: &mut State) {
    if state.live.is_some() {
        if ui
            .selectable_label(state.watching && !state.show_netsim, "实时")
            .clicked()
        {
            state.watching = true;
            state.show_netsim = false;
        }
        if ui.selectable_label(state.show_netsim, "弱网模拟").clicked() {
            state.watching = false;
            state.show_netsim = true;
            state.netsim.refresh();
        }
    }
    ui.heading("录制");
    if ui.button("从运行中的游戏抓一份").clicked() {
        state.attempt(State::grab);
    }
    if ui.button("抓联机操作").clicked() {
        state.attempt(State::grab_ops);
    }
    if ui.button("抓区块状态").clicked() {
        state.attempt(State::grab_chunks);
    }
    if ui.button("打包现场 (60s)").clicked() {
        state.attempt(bundle::grab);
    }
    ui.checkbox(&mut state.bundle_include_save, "含存档切片（可选）");
    ui.checkbox(&mut state.bundle_include_mem, "含内存转储（可选）");
    if ui.button("抓钉住对象").clicked() {
        state.attempt(State::grab_inspect);
    }
    if ui.button("抓自动报警").clicked() {
        state.attempt(State::grab_alerts);
    }
    if ui.button("当前录制报警").clicked() {
        state.open_alerts();
    }
    if ui.button("刷新列表").clicked() {
        state.files = source::recent();
    }
    ui.separator();
    let mut pick = None;
    ScrollArea::vertical().show(ui, |ui| {
        if state.files.is_empty() {
            ui.label("还没有录制。用 --probe 启动游戏，卡顿时会自动存一份。也可以把文件拖进来。");
        }
        for path in &state.files {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            ui.horizontal(|ui| {
                if ui.selectable_label(state.title == name, &*name).clicked() {
                    pick = Some(Pick::Open(path.clone()));
                }
                if ui.small_button("作对比").clicked() {
                    pick = Some(Pick::Base(path.clone()));
                }
            });
        }
    });
    match pick {
        Some(Pick::Open(p)) => state.attempt(|s| s.open(&p)),
        Some(Pick::Base(p)) => state.attempt(|s| s.open_base(&p)),
        None => {}
    }
}

fn input(ui: &Ui, state: &mut State) {
    let (step, dropped) = ui.input(|i| {
        let back = i.key_pressed(Key::ArrowLeft) as isize;
        let on = i.key_pressed(Key::ArrowRight) as isize;
        let files = i.raw.dropped_files.iter();
        (on - back, files.filter_map(|f| f.path.clone()).next_back())
    });
    if step != 0 {
        state.step(step);
    }
    if let Some(path) = dropped {
        match (&mut state.sampled, path.is_dir()) {
            // 看采样时拖进来的目录是符号和程序所在处。
            (Some(sampled), true) => sampled.use_folder(path),
            _ => state.attempt(|s| s.open(&path)),
        }
    }
}

fn notice(ui: &mut Ui, state: &State) {
    if let Some(e) = &state.notice {
        ui.colored_label(theme::DANGER, e);
    }
}

pub fn show(root: &mut Ui, state: &mut State) {
    input(root, state);
    Panel::left("files")
        .default_size(230.)
        .show_inside(root, |ui| files(ui, state));
    if state.show_netsim {
        CentralPanel::default().show_inside(root, |ui| netsim::show(ui, state));
        return;
    }
    if state.watching {
        CentralPanel::default().show_inside(root, |ui| live::show(ui, state));
        return;
    }
    if state.alerts.is_some() {
        CentralPanel::default().show_inside(root, |ui| {
            notice(ui, state);
            alerts_view::show(ui, state);
        });
        return;
    }
    if let Some(sampled) = &mut state.sampled {
        profile_view::show(root, sampled);
        return;
    }
    if let Some(bundle) = &mut state.bundle {
        let mut open_timeline = false;
        CentralPanel::default().show_inside(root, |ui| {
            ui.strong(&state.title);
            if let Some(e) = &state.notice {
                ui.colored_label(theme::DANGER, e);
            }
            bundle_view::show(ui, bundle);
            open_timeline = std::mem::take(&mut bundle.want_open_timeline);
        });
        if open_timeline {
            bundle::open_timeline(state);
        }
        return;
    }
    if let Some(chunks) = &mut state.chunks {
        CentralPanel::default().show_inside(root, |ui| {
            ui.strong(&state.title);
            if let Some(e) = &state.notice {
                ui.colored_label(theme::DANGER, e);
            }
            chunks_view::show(ui, chunks);
        });
        return;
    }
    if let Some(inspect) = &mut state.inspect {
        CentralPanel::default().show_inside(root, |ui| {
            ui.strong(&state.title);
            if let Some(e) = &state.notice {
                ui.colored_label(theme::DANGER, e);
            }
            inspect_view::show(ui, inspect);
        });
        return;
    }
    if let Some(ops) = &mut state.ops {
        CentralPanel::default().show_inside(root, |ui| {
            ui.strong(&state.title);
            if let Some(e) = &state.notice {
                ui.colored_label(theme::DANGER, e);
            }
            ops_view::show(ui, ops);
        });
        return;
    }
    if let Some(report) = &state.states {
        CentralPanel::default().show_inside(root, |ui| {
            ui.strong(&state.title);
            notice(ui, state);
            states::show(ui, report);
        });
        return;
    }
    // 一开始就要看数值时多留些地方，那张表行数多。
    let values = state.tab == crate::state::Tab::Values;
    let tables = if values { 560. } else { 260. };
    Panel::bottom("tables")
        .resizable(true)
        .default_size(tables)
        .show_inside(root, |ui| tables::show(ui, state));
    CentralPanel::default().show_inside(root, |ui| {
        ui.horizontal(|ui| {
            ui.strong(&state.title);
            for (k, v) in &state.time.meta {
                ui.label(format!("{k} {v}"));
            }
            ui.weak("滚轮缩放，拖动平移，双击看全部，左右键换帧");
        });
        notice(ui, state);
        strip::show(ui, state);
        ui.add_space(4.);
        lanes::show(ui, state);
    });
}
