//! 检查与改动来源面板：展示当前钉住方块、生物（血量/冷却/目标）或掉落物的完整状态与来源历史。

use crate::inspect::Inspect;
use crate::state::State;
use egui::{Grid, ScrollArea, Ui};
use mw_optrace::history::{ChangeCause, HistoryTarget};

impl State {
    /// 从运行中的游戏读取当前 `mw-diag/1` 并解析钉住对象的状态与改动来源。
    pub fn grab_inspect(&mut self) -> Result<(), String> {
        let text = crate::live::fetch()?;
        let inspect = Inspect::from_diag_text(&text)?;
        self.watching = false;
        self.show_netsim = false;
        self.states = None;
        self.sampled = None;
        self.ops = None;
        self.chunks = None;
        self.alerts = None;
        self.title = "实时状态与改动来源".into();
        self.inspect = Some(inspect);
        Ok(())
    }
}

const CAUSES: [(&str, &str); 6] = [
    ("player", "玩家"),
    ("machine", "机器"),
    ("blast", "爆炸"),
    ("fluid", "流体"),
    ("physics", "物理"),
    ("system", "系统"),
];

pub fn show(ui: &mut Ui, inspect: &mut Inspect) {
    let snap = &inspect.snapshot;
    ui.horizontal(|ui| {
        match snap.target {
            HistoryTarget::Block([x, y, z]) => {
                ui.heading(format!("方块 ({x}, {y}, {z})"));
            }
            HistoryTarget::Entity(id) => {
                ui.heading(format!("生物 #{id}"));
            }
            HistoryTarget::Drop(id) => {
                ui.heading(format!("掉落物 #{id}"));
            }
        }
        ui.weak(format!("游戏时刻 {} ms", snap.game_ms));
    });
    ui.separator();

    if let Some(m) = &snap.mob {
        ui.strong("生物状态");
        Grid::new("inspect_mob").num_columns(2).show(ui, |ui| {
            ui.label("种类");
            ui.monospace(&m.kind);
            ui.end_row();
            ui.label("位置 (m)");
            ui.monospace(format!(
                "({:.2}, {:.2}, {:.2})",
                m.pos_mm[0] as f64 / 1000.0,
                m.pos_mm[1] as f64 / 1000.0,
                m.pos_mm[2] as f64 / 1000.0
            ));
            ui.end_row();
            if let (Some(hp), Some(max)) = (m.hp, m.max_hp) {
                ui.label("生命");
                ui.monospace(format!("{hp} / {max}"));
                ui.end_row();
            }
            if let Some(cd) = m.cooldown_left_ms {
                ui.label("出手冷却");
                ui.monospace(format!("{cd} ms"));
                ui.end_row();
            }
            ui.label("当前目标");
            ui.monospace(m.target.as_deref().unwrap_or("无"));
            ui.end_row();
            ui.label("姿态 / 受伤序号");
            ui.monospace(format!(
                "{} / {}",
                if m.down { "倒地" } else { "正常" },
                m.hurt_seq
            ));
            ui.end_row();
        });
        ui.separator();
    }

    if let Some(d) = &snap.drop {
        ui.strong("掉落物状态");
        Grid::new("inspect_drop").num_columns(2).show(ui, |ui| {
            ui.label("物品");
            ui.monospace(format!("{} (#{}) ×{}", d.item_name, d.item, d.count));
            ui.end_row();
            ui.label("位置 (m)");
            ui.monospace(format!(
                "({:.2}, {:.2}, {:.2})",
                d.pos_mm[0] as f64 / 1000.0,
                d.pos_mm[1] as f64 / 1000.0,
                d.pos_mm[2] as f64 / 1000.0
            ));
            ui.end_row();
            ui.label("存在 / 拾取冷却");
            ui.monospace(format!("{} ms / {} ms", d.age_ms, d.pickup_delay_ms));
            ui.end_row();
        });
        ui.separator();
    }

    if !snap.state_lines.is_empty() {
        ui.strong("状态字段");
        Grid::new("inspect_state").num_columns(2).show(ui, |ui| {
            for (k, v) in &snap.state_lines {
                ui.label(k);
                ui.monospace(v);
                ui.end_row();
            }
        });
        ui.separator();
    }

    ui.horizontal(|ui| {
        ui.strong("改动来源历史");
        if ui
            .selectable_label(inspect.cause_filter.is_none(), "全部")
            .clicked()
        {
            inspect.cause_filter = None;
        }
        for (code, label) in CAUSES {
            if ui
                .selectable_label(inspect.cause_filter == Some(code), label)
                .clicked()
            {
                inspect.cause_filter = Some(code);
            }
        }
    });

    ScrollArea::vertical().show(ui, |ui| {
        let rows: Vec<_> = snap
            .history
            .iter()
            .filter(|r| inspect.cause_filter.is_none_or(|f| r.cause.code() == f))
            .collect();
        if rows.is_empty() {
            ui.weak("暂无匹配的改动来源记录");
            return;
        }
        Grid::new("inspect_history")
            .striped(true)
            .num_columns(4)
            .show(ui, |ui| {
                ui.strong("序号");
                ui.strong("游戏时刻");
                ui.strong("来源");
                ui.strong("详情");
                ui.end_row();
                for rec in rows {
                    ui.monospace(format!("#{}", rec.seq));
                    ui.monospace(format!("{} ms", rec.game_ms));
                    let cause_text = match &rec.cause {
                        ChangeCause::Player { player, op } => {
                            format!("玩家 p{player} op#{op}")
                        }
                        ChangeCause::Machine { pos, kind } => {
                            format!("机器 {kind} ({},{},{})", pos[0], pos[1], pos[2])
                        }
                        ChangeCause::Blast { owner } if *owner == 0 => "爆炸 (信号)".into(),
                        ChangeCause::Blast { owner } => format!("爆炸 p{owner}"),
                        ChangeCause::Fluid => "流体".into(),
                        ChangeCause::Physics => "物理".into(),
                        ChangeCause::System { tag } => format!("系统 #{tag}"),
                    };
                    ui.label(cause_text);
                    ui.monospace(&rec.detail);
                    ui.end_row();
                }
            });
    });
}
