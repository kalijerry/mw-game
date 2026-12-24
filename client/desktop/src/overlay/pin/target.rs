//! F3+I 钉住目标转换与生物/掉落物/改动来源格式化。

use mw_net::optrace::history::{ChangeCause, ChangeRecord, DropInspect, HistoryTarget, MobInspect};
use mw_play::AimTarget;
use mw_ui::i18n::{tr, tr_args};

/// 将客户端准星目标映射为服务端检查协议目标。
pub(super) fn to_history_target(target: AimTarget) -> HistoryTarget {
    match target {
        AimTarget::Block(cell) => HistoryTarget::Block(cell.to_array()),
        AimTarget::Actor(id) => HistoryTarget::Entity(id),
        AimTarget::Drop(id) => HistoryTarget::Drop(id),
    }
}

/// 钉住面板标题行。
pub(super) fn head_text(target: AimTarget) -> String {
    match target {
        AimTarget::Block(cell) => {
            let (x, y, z) = (cell.x.to_string(), cell.y.to_string(), cell.z.to_string());
            tr_args("desk.pin.head", &[("x", &x), ("y", &y), ("z", &z)])
        }
        AimTarget::Actor(id) => {
            let id_s = id.to_string();
            tr_args("desk.pin.head_actor", &[("id", &id_s)])
        }
        AimTarget::Drop(id) => {
            let id_s = id.to_string();
            tr_args("desk.pin.head_drop", &[("id", &id_s)])
        }
    }
}

/// 把服务端返回的生物状态格式化为面板行（含血量、剩余冷却、当前目标）。
pub(super) fn format_mob_lines(m: &MobInspect) -> Vec<String> {
    let mut lines = Vec::new();
    if let (Some(hp), Some(max_hp)) = (m.hp, m.max_hp) {
        let (hp_s, max_s) = (hp.to_string(), max_hp.to_string());
        lines.push(tr_args(
            "desk.pin.mob_hp",
            &[("hp", &hp_s), ("max", &max_s)],
        ));
    }
    if let Some(cd) = m.cooldown_left_ms {
        let cd_s = cd.to_string();
        lines.push(tr_args("desk.pin.mob_cd", &[("ms", &cd_s)]));
    }
    if let Some(tgt) = &m.target {
        lines.push(tr_args("desk.pin.mob_target", &[("target", tgt.as_str())]));
    } else if m.hp.is_some() {
        let none = tr("desk.pin.none");
        lines.push(tr_args("desk.pin.mob_target", &[("target", none.as_str())]));
    }
    if m.down {
        lines.push(tr("desk.pin.mob_down"));
    }
    let seq_s = m.hurt_seq.to_string();
    lines.push(tr_args("desk.pin.mob_hurt", &[("seq", &seq_s)]));
    lines
}

/// 把服务端返回的掉落物状态格式化为面板行。
pub(super) fn format_drop_lines(d: &DropInspect) -> Vec<String> {
    let count_s = d.count.to_string();
    let age_s = (d.age_ms / 1000).to_string();
    let delay_s = format!("{:.1}", d.pickup_delay_ms as f64 / 1000.0);
    vec![
        tr_args(
            "desk.pin.drop_item",
            &[("item", d.item_name.as_str()), ("count", &count_s)],
        ),
        tr_args(
            "desk.pin.drop_time",
            &[("age", &age_s), ("delay", &delay_s)],
        ),
    ]
}

/// 把一条改动来源记录格式化为面板行。
pub(super) fn format_history_line(rec: &ChangeRecord) -> String {
    let t_s = rec.game_ms.to_string();
    let cause = match &rec.cause {
        ChangeCause::Player { player, op } => {
            let (p_s, op_s) = (player.to_string(), op.to_string());
            tr_args("desk.pin.cause_player", &[("player", &p_s), ("op", &op_s)])
        }
        ChangeCause::Machine { kind, .. } => {
            tr_args("desk.pin.cause_machine", &[("kind", kind.as_str())])
        }
        ChangeCause::Blast { owner } => {
            let who = if *owner == 0 {
                tr("desk.pin.cause_signal")
            } else {
                format!("p{owner}")
            };
            tr_args("desk.pin.cause_blast", &[("owner", who.as_str())])
        }
        ChangeCause::Fluid => tr("desk.pin.cause_fluid"),
        ChangeCause::Physics => tr("desk.pin.cause_physics"),
        ChangeCause::System { tag } => {
            let tag_s = tag.to_string();
            tr_args("desk.pin.cause_system", &[("tag", &tag_s)])
        }
    };
    tr_args(
        "desk.pin.history_row",
        &[
            ("t", t_s.as_str()),
            ("cause", cause.as_str()),
            ("detail", rec.detail.as_str()),
        ],
    )
}
