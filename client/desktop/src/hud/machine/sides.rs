use super::*;

pub(super) fn draw(ui: &Ui, at: Pos2, v: &Value, m: Machine, channel: Channel) -> Option<Action> {
    let p = ui.painter();
    let item = channel == Channel::Item;
    for (tab, x, label, enabled) in [
        (Channel::Item, 0., "物品", m.block != Block::Generator),
        (Channel::Power, 132., "电力", m.block != Block::Warehouse),
    ] {
        let color = if tab == channel { GOLD } else { WHITE };
        let area = rect(at + vec2(x, 74.), 122., 38.);
        if button(ui, area, ("channel", tab), label, color, enabled) {
            return Some(Action::Open(Panel::Machine(m.cell, Some(tab))));
        }
    }
    let auto = item && matches!(m.block, Block::Press | Block::Assembler);
    if auto {
        let (label, color) = if automatic(v, m.block) {
            ("自动输出    开", MINT)
        } else {
            ("自动输出    关", ALERT)
        };
        if button(
            ui,
            rect(at + vec2(356., 74.), 204., 38.),
            "auto",
            label,
            color,
            true,
        ) {
            return Some(Action::ToggleOutput);
        }
    }
    let mut action = None;
    for face in Face::ALL {
        let i = face.index();
        let mode = if item { m.items[i] } else { m.power[i] };
        let pos = at + offset(face);
        if let Some(change) = side(ui, pos, face, mode, m.neighbors[i]) {
            action = Some(Action::Face(face, change));
        }
    }
    card(p, rect(at + vec2(356., 132.), 204., 253.), 10, TILE);
    icons::block(p, at + vec2(458., 184.), 74., m.block);
    text(p, at + vec2(458., 240.), MID, m.block.label(), 17., WHITE);
    let tip = match (m.block, channel) {
        (Block::Generator, _) => "向电缆供电",
        (_, Channel::Power) => "从电缆接收电力",
        (Block::Press, _) => "向装配机输出冲压件",
        (Block::Assembler, _) => "接收冲压件，输出齿轮",
        _ => "从装配机接收齿轮",
    };
    text(p, at + vec2(458., 270.), MID, tip, 14., MINT);
    p.hline(
        at.x + 373.0..=at.x + 543.,
        at.y + 291.,
        (1., Color::from_white_alpha(32)),
    );
    let guide = if auto && !automatic(v, m.block) {
        "自动输出关闭时\n点击机器输出槽送出"
    } else {
        "中间是机器正面\n左下角是背面"
    };
    text(p, at + vec2(458., 336.), MID, guide, 14., SOFT);
    let hint = "左键  切换模式        右键  反向切换        Shift + 左键  关闭该面";
    text(p, at + vec2(280., 411.), MID, hint, 14., SOFT);
    if button(
        ui,
        rect(at + vec2(0., 435.), 560., 42.),
        "back_device",
        "返回设备",
        WHITE,
        true,
    ) {
        return Some(Action::Open(Panel::Machine(m.cell, None)));
    }
    action
}

// Corresponds to the machine face visible when standing in front of its controls.
fn offset(face: Face) -> egui::Vec2 {
    let (col, row) = match face {
        Face::Top => (1., 0.),
        Face::Left => (0., 1.),
        Face::Front => (1., 1.),
        Face::Right => (2., 1.),
        Face::Back => (0., 2.),
        Face::Bottom => (1., 2.),
    };
    vec2(col * 115., 132. + row * 87.)
}

fn side(ui: &Ui, pos: Pos2, face: Face, mode: Mode, neighbor: Option<Block>) -> Option<Change> {
    let p = ui.painter();
    let area = rect(pos, 106., 79.);
    let color = match mode {
        Mode::Off => SOFT.gamma_multiply(0.72),
        Mode::Input => Color::from_rgb(255, 138, 120),
        Mode::Output => Color::from_rgb(110, 190, 255),
        Mode::Both => Color::from_rgb(211, 167, 255),
    };
    let next = neighbor.map_or("无", Block::label);
    let title = format!("{}    {}\n相邻方块    {next}", face.label(), mode.label());
    let response = ui
        .interact(area, ui.id().with(("port", face)), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(title);
    let fill = TILE.lerp_to_gamma(color, if response.hovered() { 0.26 } else { 0.075 });
    let edge = if response.hovered() {
        WHITE
    } else {
        color.gamma_multiply(0.72)
    };
    p.rect(area, 9, fill, (1.3, edge), egui::StrokeKind::Inside);
    let center = area.center();
    text(p, center - vec2(0., 22.), MID, face.label(), 14., WHITE);
    text(p, center, MID, mode.label(), 16., color);
    if let Some(block) = neighbor {
        icons::block(p, center + vec2(-24., 22.), 17., block);
        text(p, center + vec2(11., 22.), MID, next, 12., SOFT);
    } else {
        text(p, center + vec2(0., 22.), MID, "无邻接", 12., SOFT);
    }
    if response.secondary_clicked() {
        Some(Change::Previous)
    } else if response.clicked() {
        Some(if ui.input(|i| i.modifiers.shift) {
            Change::Disable
        } else {
            Change::Next
        })
    } else {
        None
    }
}
