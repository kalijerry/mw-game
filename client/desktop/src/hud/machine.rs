//! Device controls read the same inventory, links and production state as the terminal.
use super::*;
use panels::button;

mod process;
mod sides;
#[cfg(test)]
mod tests;

pub(super) fn draw(
    ui: &mut Ui,
    at: Pos2,
    s: &Status<'_>,
    machine: Machine,
    channel: Option<Channel>,
) -> Option<Action> {
    if let Some(channel) = channel {
        return sides::draw(ui, at, s.view, machine, channel);
    }
    let action = match machine.block {
        Block::Press | Block::Assembler => process::draw(ui, at, s, machine.block),
        Block::Generator => generator(ui, at, s),
        Block::Warehouse => warehouse(ui, at, s.view),
        _ => return None,
    };
    let default = if machine.block == Block::Generator {
        Channel::Power
    } else {
        Channel::Item
    };
    let setup = rect(at + vec2(0., 435.), 274., 42.);
    if button(ui, setup, "sides", "侧面配置", WHITE, true) {
        return Some(Action::Open(Panel::Machine(machine.cell, Some(default))));
    }
    let orders = setup.translate(vec2(286., 0.));
    if button(ui, orders, "terminal", "打开生产终端", GOLD, true) {
        return Some(Action::Open(Panel::Orders));
    }
    action
}

fn automatic(v: &Value, b: Block) -> bool {
    let key = if b == Block::Press {
        "press_auto"
    } else {
        "assembly_auto"
    };
    v[key].as_bool().unwrap_or_default()
}

fn lamp(p: &Painter, at: Pos2, label: &str, on: bool) {
    let tint = if on { MINT } else { ALERT };
    let bounds = text(p, at, RIGHT, label, 15., tint);
    p.circle_filled(bounds.left_center() - vec2(12., 0.), 4., tint);
}

fn generator(ui: &Ui, at: Pos2, s: &Status<'_>) -> Option<Action> {
    let p = ui.painter();
    card(p, rect(at + vec2(0., 73.), 560., 115.), 12, TILE);
    icons::block(p, at + vec2(66., 129.), 82., Block::Generator);
    text(p, at + vec2(126., 115.), LEFT, "产线总电源", 19., WHITE);
    text(
        p,
        at + vec2(126., 146.),
        LEFT,
        "通过电缆向连接的设备供电",
        14.,
        SOFT,
    );
    lamp(
        p,
        at + vec2(537., 115.),
        if s.power { "已接通" } else { "已断开" },
        s.power,
    );
    let links = count(s.view, "links");
    for (i, (device, mask)) in [(Block::Press, 1), (Block::Assembler, 2)]
        .into_iter()
        .enumerate()
    {
        let pos = at + vec2(0., 225. + i as f32 * 56.);
        icons::block(p, pos + vec2(25., 0.), 34., device);
        text(p, pos + vec2(58., 0.), LEFT, device.label(), 16., WHITE);
        let live = links & mask != 0;
        let label = if live {
            "供电正常"
        } else if !s.power {
            "总电源关闭"
        } else {
            "未供电"
        };
        lamp(p, pos + vec2(534., 0.), label, live);
    }
    p.hline(
        at.x..=at.x + 560.,
        at.y + 253.,
        (1., Color::from_white_alpha(27)),
    );
    let hint = "若机器未通电，请检查电缆以及发电机输出面和设备输入面。";
    text(p, at + vec2(0., 333.), LEFT, hint, 14., SOFT);
    let toggle = if s.power {
        "切断总电源"
    } else {
        "接通总电源"
    };
    button(
        ui,
        rect(at + vec2(0., 365.), 560., 42.),
        "power",
        toggle,
        if s.power { ALERT } else { MINT },
        true,
    )
    .then_some(Action::TogglePower)
}

fn warehouse(ui: &Ui, at: Pos2, view: &Value) -> Option<Action> {
    let p = ui.painter();
    let raw = count(view, "raw");
    let stock = count(view, "stock");
    for (i, (label, qty, limit, color)) in [
        ("原料", raw, count(view, "raw_capacity"), MINT),
        ("精密齿轮", stock, count(view, "capacity"), GOLD),
    ]
    .into_iter()
    .enumerate()
    {
        let pos = at + vec2(0., 73. + 113. * i as f32);
        card(p, rect(pos, 560., 100.), 10, TILE);
        if i == 0 {
            icons::block(p, pos + vec2(34., 29.), 30., Block::Plate);
        } else {
            icons::gear(p, pos + vec2(34., 29.));
        }
        text(p, pos + vec2(62., 29.), LEFT, label, 17., WHITE);
        let quantity = format!("{} / {}", number(qty), number(limit));
        text(p, pos + vec2(540., 29.), RIGHT, quantity, 17., color);
        let start = pos + vec2(20., 53.);
        p.rect_filled(rect(start, 520., 6.), 3, INK);
        let fraction = qty as f32 / limit.max(1) as f32;
        if fraction > 0. {
            p.rect_filled(rect(start, 520. * fraction, 6.), 3, color);
        }
        let detail = if i == 0 {
            format!(
                "已预留 {}    可用 {}",
                number(count(view, "reserved")),
                number(count(view, "available"))
            )
        } else {
            format!("累计领取 {}", number(count(view, "collected")))
        };
        text(p, pos + vec2(20., 79.), LEFT, detail, 14., SOFT);
    }
    let connected = count(view, "links") & 8 != 0;
    text(p, at + vec2(0., 320.), LEFT, "装配机入库管", 15., WHITE);
    lamp(
        p,
        at + vec2(540., 320.),
        if connected { "已连通" } else { "未连通" },
        connected,
    );
    let room = count(view, "raw_capacity").saturating_sub(raw).min(10_000);
    let area = rect(at + vec2(0., 365.), 274., 42.);
    let add = format!("补充原料  +{}", number(room));
    if button(ui, area, "supply", add, MINT, room > 0) {
        return Some(Action::Command("supply", room as u32));
    }
    let take = area.translate(vec2(286., 0.));
    button(ui, take, "collect", "领取全部成品", MINT, stock > 0)
        .then_some(Action::Command("collect", 0))
}
