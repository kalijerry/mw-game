use super::*;

pub(super) fn button(
    ui: &Ui,
    area: Rect,
    key: impl std::hash::Hash,
    label: impl ToString,
    tint: Color,
    enabled: bool,
) -> bool {
    let p = ui.painter();
    let (bg, fg) = if tint == GOLD {
        (GOLD, INK)
    } else {
        (TILE, tint)
    };
    if !enabled {
        p.rect_filled(area, 8, TILE.gamma_multiply(0.5));
        text(p, area.center(), MID, label, 15., SOFT.gamma_multiply(0.6));
        return false;
    }
    let response = ui
        .interact(area, ui.id().with(key), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if response.is_pointer_button_down_on() {
        bg.lerp_to_gamma(INK, 0.25)
    } else if response.hovered() {
        bg.lerp_to_gamma(WHITE, 0.14)
    } else {
        bg
    };
    p.rect_filled(area, 8, fill);
    text(p, area.center(), MID, label, 15., fg);
    response.clicked()
}

pub(super) fn draw(hud: &mut Hud, ui: &mut Ui, s: &Status<'_>) -> Option<Action> {
    let (size, title) = match s.panel {
        Panel::Menu if hud.confirmation.is_some() => (vec2(432., 200.), "确认操作"),
        Panel::Menu => (vec2(450., 476.), "工场菜单"),
        Panel::Help => (vec2(584., 486.), "操作指南"),
        Panel::Orders => (vec2(608., 516.), "生产订单"),
        Panel::Play => return None,
    };
    let area = Rect::from_center_size(ui.max_rect().center(), size);
    let origin = area.min + vec2(24., 0.);
    let p = ui.painter();
    card(p, area, 18, INK);
    icons::logo(p, origin + vec2(14., 36.));
    text(p, origin + vec2(40., 36.), LEFT, title, 22., WHITE);
    if !s.toast.is_empty() {
        play::chip(p, area.center_top() - vec2(0., 22.), s.toast, 15., MINT);
    }
    if let Some(action) = hud.confirmation.take() {
        return confirm(hud, ui, origin, action);
    }
    let close = rect(area.right_top() + vec2(-132., 19.), 108., 34.);
    if button(ui, close, "return", "返回游戏", MINT, true) {
        return Some(Action::Open(Panel::Play));
    }
    if s.view["freight"].is_object() {
        return match s.panel {
            Panel::Help => freight_help(ui, origin),
            Panel::Menu => menu_options(hud, ui, origin, true),
            _ => None,
        };
    }
    match s.panel {
        Panel::Menu => menu(hud, ui, origin),
        Panel::Orders => orders::draw(hud, ui, origin, s),
        Panel::Help => help(ui, origin),
        Panel::Play => None,
    }
}

fn menu(hud: &mut Hud, ui: &Ui, at: Pos2) -> Option<Action> {
    menu_options(hud, ui, at, false)
}

fn menu_options(hud: &mut Hud, ui: &Ui, at: Pos2, freight: bool) -> Option<Action> {
    text(
        ui.painter(),
        at + vec2(0., 81.),
        LEFT,
        "海岬工场    /    单人世界已暂停",
        15.,
        SOFT,
    );
    let items = [
        ("生产订单", Action::Open(Panel::Orders), GOLD),
        ("操作指南", Action::Open(Panel::Help), WHITE),
        ("保存进度", Action::Save, WHITE),
        ("读取存档", Action::Load, WHITE),
        ("重开示范产线", Action::New(true), WHITE),
        ("新建空白工场", Action::New(false), WHITE),
        ("返回起点", Action::Home, WHITE),
        ("退出游戏", Action::Quit, ALERT),
    ];
    for (i, item) in items.into_iter().enumerate() {
        let (label, cmd, tint) = if freight && item.1 == Action::Open(Panel::Orders) {
            ("重开物流试场", Action::Transport, GOLD)
        } else {
            item
        };
        let pos = at + vec2((i % 2) as f32 * 207., 112. + (i / 2) as f32 * 61.);
        if button(ui, rect(pos, 195., 48.), cmd, label, tint, true) {
            if matches!(
                cmd,
                Action::Load | Action::New(_) | Action::Quit | Action::Transport
            ) {
                hud.confirmation = Some(cmd);
            } else {
                return Some(cmd);
            }
        }
    }
    if !freight
        && button(
            ui,
            rect(at + vec2(0., 356.), 402., 44.),
            "freight",
            "物流试场    ·    拆管、拾取与换管",
            MINT,
            true,
        )
    {
        hud.confirmation = Some(Action::Transport);
    }
    text(
        ui.painter(),
        at + vec2(0., if freight { 380. } else { 434. }),
        LEFT,
        if freight {
            "物流试场单独存档。读取只恢复本试场。"
        } else {
            "读取工场存档。物流试场使用独立存档。"
        },
        14.,
        SOFT,
    );
    None
}

fn confirm(hud: &mut Hud, ui: &Ui, at: Pos2, action: Action) -> Option<Action> {
    let label = match action {
        Action::Transport => "新建物流试场",
        Action::New(true) => "重开示范产线",
        Action::New(false) => "新建空白工场",
        Action::Load => "读取存档",
        _ => "退出游戏",
    };
    let question = format!("确定要{label}吗？");
    let desc = if matches!(action, Action::New(_) | Action::Transport) {
        "当前工场将被替换，请确认已保留所需进度。"
    } else {
        "请确认已保存需要保留的进度。"
    };
    text(ui.painter(), at + vec2(0., 80.), LEFT, question, 17., WHITE);
    text(ui.painter(), at + vec2(0., 108.), LEFT, desc, 14., SOFT);
    if button(
        ui,
        rect(at + vec2(0., 139.), 186., 39.),
        "back",
        "取消",
        WHITE,
        true,
    ) {
        return None;
    }
    if button(
        ui,
        rect(at + vec2(198., 139.), 186., 39.),
        "accept",
        label,
        GOLD,
        true,
    ) {
        return Some(action);
    }
    hud.confirmation = Some(action);
    None
}

fn help(ui: &Ui, at: Pos2) -> Option<Action> {
    let p = ui.painter();
    let rows = [
        (
            "W A S D    /    鼠标",
            "移动和环顾。空格跳跃，Ctrl 冲刺，Shift 潜行",
        ),
        ("F    /    空格    /    Shift", "切换飞行，飞行时上升或下降"),
        ("1 – 8    /    滚轮", "切换快捷栏物品"),
        ("左键    /    右键", "拆除方块，或在选中表面放置方块"),
        ("Z    /    R", "撤销建造操作，或返回起点"),
        ("E    /    O    /    G", "检查设备，打开订单台，切换总电源"),
        ("P    /    T    /    K", "暂停生产，调整生产倍率，保存进度"),
        ("H    /    Esc", "查看帮助。Esc 打开菜单或关闭面板"),
    ];
    for (i, (keys, info)) in rows.iter().enumerate() {
        let pos = at + vec2(0., 85. + i as f32 * 31.);
        text(p, pos, LEFT, keys, 15., GOLD);
        text(p, pos + vec2(168., 0.), LEFT, info, 15., WHITE);
    }
    p.rect_filled(rect(at + vec2(0., 332.), 536., 78.), 10, TILE);
    let guide = concat!(
        "用电缆把发电机接到冲压机和装配机。用运输管依次连接冲压机、\n",
        "装配机和仓库。每种设备可放一台。每段至少铺一格管或线。"
    );
    text(p, at + vec2(16., 371.), LEFT, guide, 15., SOFT);
    let start = rect(at + vec2(0., 424.), 536., 39.);
    button(ui, start, "orders", "打开订单台", GOLD, true).then_some(Action::Open(Panel::Orders))
}

fn freight_help(ui: &Ui, at: Pos2) -> Option<Action> {
    let rows = [
        ("WASD   /   鼠标", "走近自动拾取，转动视角瞄准管道"),
        ("左键", "拆下管件。普通管散落货物，密封管保货"),
        (
            "1   /   2   /   滚轮",
            "选择普通管或密封管，优先放置有货的管件",
        ),
        ("右键", "放管，或在收货箱取货、发货箱放入散货"),
        ("Shift + 右键", "贴着货箱放管"),
        ("P   /   T", "暂停运输或调整时间倍率"),
        ("F   /   R", "切换飞行或返回起点"),
        ("K   /   Esc", "单独保存物流试场，或打开菜单"),
    ];
    let p = ui.painter();
    for (i, (keys, info)) in rows.iter().enumerate() {
        let pos = at + vec2(0., 85. + i as f32 * 31.);
        text(p, pos, LEFT, keys, 15., GOLD);
        text(p, pos + vec2(154., 0.), LEFT, info, 15., WHITE);
    }
    p.rect_filled(rect(at + vec2(0., 332.), 536., 78.), 10, TILE);
    text(p, at + vec2(16., 371.), LEFT,
        "用管道连接左侧发货箱和右侧收货箱。慢管会限制整线吞吐。\n断开后货物留在各自管段。收货箱满时先取货，运输就会继续。",
        15., SOFT);
    button(
        ui,
        rect(at + vec2(0., 424.), 536., 39.),
        "resume",
        "回到物流试场",
        MINT,
        true,
    )
    .then_some(Action::Open(Panel::Play))
}
