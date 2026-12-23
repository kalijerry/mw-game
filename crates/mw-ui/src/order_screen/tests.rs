use super::*;

fn press(s: &mut OrderScreen, r: Rect) -> Vec<UiAction> {
    s.event(&UiEvent::Move {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn amount_is_typed_or_stepped_and_a_short_plan_cannot_start() {
    let mut s = OrderScreen::new((800.0, 600.0), 3);
    let plus_ten = s.step_rect(5);
    press(&mut s, plus_ten);
    assert_eq!(s.amount(), 10);
    let minus_one = s.step_rect(0);
    press(&mut s, minus_one);
    assert_eq!(s.amount(), 9);
    s.event(&UiEvent::Char('5'));
    assert_eq!(s.amount(), 95);
    let keep = s.keep_rect();
    assert_eq!(
        press(&mut s, keep),
        vec![UiAction::OrderKeep { item: 3, qty: 95 }]
    );
    let next = s.confirm_rect();
    assert_eq!(
        press(&mut s, next),
        vec![UiAction::OrderPlan { item: 3, qty: 95 }]
    );
    s.show_plan(Vec::new(), false);
    assert!(press(&mut s, next).is_empty(), "缺料不能开工");
    s.show_plan(Vec::new(), true);
    assert_eq!(
        press(&mut s, next),
        vec![UiAction::OrderStart { item: 3, qty: 95 }]
    );
    s.show_jobs(vec![OrderLine {
        id: 7,
        item: 3,
        qty: 95,
        done: 0,
        total: 2,
        status: String::new(),
        stuck: false,
        action: String::new(),
    }]);
    let cancel = s.cancel_rect(0);
    assert_eq!(press(&mut s, cancel), vec![UiAction::OrderCancel { id: 7 }]);
}

#[test]
fn order_sounds_and_light_metal_controls_are_consistent() {
    use crate::draw::{DrawCmd, DrawList};
    use crate::skin::Look;
    use mw_items::ItemRegistry;
    let items =
        ItemRegistry::from_json(r#"{"items":[{"key":"a","name":"a","category":"material"}]}"#)
            .unwrap();
    let mut s = OrderScreen::new((800.0, 600.0), 0);
    let mut out = DrawList {
        look: Look::Light,
        ..Default::default()
    };
    s.draw(&items, &mut out);
    assert!(s.take_sounds().is_empty());
    assert!(out.cmds.iter().all(|c| match c {
        DrawCmd::Fill { color, .. } => *color != STEEL && *color != STEEL_DARK && *color != WELL,
        _ => true,
    }));
    let plus = s.step_rect(4);
    press(&mut s, plus);
    assert_eq!(s.take_sounds(), vec![UiSound::Click]);
    s.show_plan(Vec::new(), false);
    let start = s.confirm_rect();
    assert!(press(&mut s, start).is_empty());
    assert_eq!(s.take_sounds(), vec![UiSound::Denied]);
    let back = s.back_rect();
    press(&mut s, back);
    assert_eq!(s.take_sounds(), vec![UiSound::Back]);
}

#[test]
fn plan_puts_missing_first_and_jobs_tween_honors_reduced_motion() {
    use crate::draw::{DrawCmd, DrawList};
    use crate::skin::Look;
    use mw_items::ItemRegistry;
    let items = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"a","name":"OkItem","category":"material"},
            {"key":"b","name":"ShortItem","category":"material"}
        ]}"#,
    )
    .unwrap();
    let mut s = OrderScreen::new((800.0, 600.0), 0);
    s.set_stock(Some(12));
    s.show_plan(
        vec![
            PlanLine {
                item: 0,
                used: 10,
                missing: 0,
                made: 0,
            },
            PlanLine {
                item: 1,
                used: 2,
                missing: 8,
                made: 0,
            },
        ],
        false,
    );
    let mut out = DrawList {
        look: Look::Dark,
        ..Default::default()
    };
    s.draw(&items, &mut out);
    assert!(
        out.cmds.iter().any(|c| matches!(
            c,
            DrawCmd::FillRounded { color, .. } if *color == Look::Dark.tokens().func_danger.bg
        )),
        "missing row should be highlighted with danger tint"
    );

    let line = |done| OrderLine {
        id: 1,
        item: 0,
        qty: 10,
        done,
        total: 10,
        status: crate::i18n::tr("ui.order.state.no_power"),
        stuck: true,
        action: "撤单".into(),
    };
    s.show_jobs(vec![line(0)]);
    s.show_jobs(vec![line(10)]);
    assert!(s.tick(0.016, false));
    let mid = s.progress_frac(&line(10));
    assert!(mid > 0.0 && mid < 1.0);
    assert!(s.tick(0.016, true));
    assert_eq!(s.progress_frac(&line(10)), 1.0);
}

#[test]
fn ui_tick_advances_order_progress_and_respects_reduced_motion() {
    use crate::ui::{Data, Screen, Ui};
    use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};
    let items = ItemRegistry::default();
    let recipes = RecipeRegistry::default();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut ui = Ui::new((800.0, 600.0), crate::settings::Settings::default());
    ui.open_order(0);
    let mk = |done| OrderLine {
        id: 42,
        item: 0,
        qty: 10,
        done,
        total: 10,
        status: String::new(),
        stuck: false,
        action: String::new(),
    };
    ui.order_screen().unwrap().show_jobs(vec![mk(0)]);
    ui.order_screen().unwrap().show_jobs(vec![mk(10)]);
    ui.event(&UiEvent::Tick { dt: 0.05 }, &data, &mut player, None);
    let Screen::Order(order) = &ui.screen else {
        panic!("expected Order screen");
    };
    let stepped = order.progress_frac(&mk(10));
    assert!(stepped > 0.0 && stepped < 1.0, "ui tick must advance tween");

    ui.settings.accessibility.reduced_motion = true;
    ui.event(&UiEvent::Tick { dt: 0.016 }, &data, &mut player, None);
    let Screen::Order(order) = &ui.screen else {
        panic!("expected Order screen");
    };
    assert_eq!(order.progress_frac(&mk(10)), 1.0);
}
