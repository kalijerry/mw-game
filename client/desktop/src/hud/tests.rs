use super::*;
use egui::{Event, PointerButton, RawInput, Shape};
use serde_json::json;

#[test]
fn display_time_and_units() {
    assert_eq!(number(0), "0");
    assert_eq!(number(1_001_094), "1,001,094");
    let job = json!({"status":"running", "eta_ms":1225000});
    assert_eq!(eta(&job, &json!({"now_ms":385000})), "剩余 14 分 00 秒");
    let job = json!({"status":"blocked", "blocked_reason":"pipe_broken"});
    assert_eq!(eta(&job, &Value::Null), "运输管断开");
    let job = json!({"status":"blocked", "blocked_reason":"queue_full"});
    assert_eq!(eta(&job, &Value::Null), "等待下游腾出空间");
    let job = json!({"status":"blocked", "blocked_reason":"raw_shortage", "shortage":20_000});
    assert_eq!(eta(&job, &Value::Null), "缺少 20,000 件原料");
    let job = json!({"status":"blocked", "blocked_reason":"warehouse_full"});
    let view = json!({"capacity":10000,"stock":5000,"batch_units":100});
    assert_eq!(eta(&job, &view), "交付前需取货");
    let view = json!({"capacity":10000,"stock":10000,"batch_units":100});
    assert_eq!(eta(&job, &view), "成品仓已满");
    let view = json!({"capacity":10000,"stock":9950,"batch_units":100});
    assert_eq!(eta(&job, &view), "仓位不足一批");
}

#[test]
fn terminal_requires_space_for_a_whole_batch() {
    let mut screen = Screen::default();
    screen.view["batch_units"] = json!(100);
    screen.view["capacity"] = json!(10_000);
    for (stock, label) in [
        (10_000, "成品仓已满"),
        (9950, "仓位不足一批"),
        (9900, "线路正常"),
    ] {
        screen.view["stock"] = json!(stock);
        let out = screen.frame(Panel::Orders, vec![], false).1;
        assert!(
            out.shapes
                .iter()
                .any(|s| { matches!(&s.shape, Shape::Text(t) if t.galley.text() == label) }),
            "missing {label}"
        );
    }
}

struct Screen {
    hud: Hud,
    ctx: Context,
    view: Value,
    plan: Option<Value>,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            hud: Hud::default(),
            ctx: Context::default(),
            view: json!({
                "links":31, "raw_capacity":30000, "raw":25900, "stock":3000,
                "orders":[{"id":1,"status":"running","units":10000,"delivered":3000}]
            }),
            plan: None,
        }
    }
}

impl Screen {
    fn frame(
        &mut self,
        panel: Panel,
        events: Vec<Event>,
        shift: bool,
    ) -> (Option<Action>, egui::FullOutput) {
        let state = Status {
            panel,
            view: &self.view,
            power: true,
            paused: false,
            speed: 5,
            selected: 5,
            flying: false,
            target: None,
            toast: "",
            locked: false,
            machine: None,
            plan: self.plan.as_ref(),
        };
        let input = RawInput {
            screen_rect: Some(rect(Pos2::ZERO, 960., 600.)),
            modifiers: egui::Modifiers {
                shift,
                ..Default::default()
            },
            events,
            ..Default::default()
        };
        let mut action = None;
        let out = self
            .ctx
            .run(input, |ctx| action = self.hud.draw(ctx, &state));
        (action, out)
    }

    fn click(&mut self, panel: Panel, label: &str) -> Option<Action> {
        self.pointer(panel, label, PointerButton::Primary, false)
    }

    fn pointer(
        &mut self,
        panel: Panel,
        label: &str,
        button: PointerButton,
        shift: bool,
    ) -> Option<Action> {
        let out = self.frame(panel, vec![], shift).1;
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing label {label}"));
        let mut action = None;
        for pressed in [true, false] {
            action = self
                .frame(
                    panel,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button,
                            pressed,
                            modifiers: egui::Modifiers {
                                shift,
                                ..Default::default()
                            },
                        },
                    ],
                    shift,
                )
                .0;
        }
        action
    }
}

#[test]
fn replacing_progress_requires_confirmation() {
    let mut screen = Screen::default();
    for (label, action) in [
        ("新建空白工场", Action::New(false)),
        ("重开示范产线", Action::New(true)),
        ("读取存档", Action::Load),
        ("退出游戏", Action::Quit),
    ] {
        assert_eq!(screen.click(Panel::Menu, label), None);
        assert_eq!(screen.click(Panel::Menu, "取消"), None);
        assert_eq!(screen.click(Panel::Menu, label), None);
        assert_eq!(screen.click(Panel::Menu, label), Some(action));
    }
}

#[test]
fn order_commands_carry_the_visible_values() {
    let mut screen = Screen::default();
    assert_eq!(
        screen.click(Panel::Menu, "生产终端"),
        Some(Action::Open(Panel::Orders))
    );
    for (label, command, value) in [
        ("取消订单", "cancel", 1),
        ("补充原料  +4,100", "supply", 4100),
        ("领取全部成品", "collect", 0),
    ] {
        assert_eq!(
            screen.click(Panel::Orders, label),
            Some(Action::Command(command, value))
        );
    }
    assert_eq!(screen.click(Panel::Play, "订单"), None);
}

#[test]
fn gear_slot_distinguishes_taking_stock_from_crafting() {
    use PointerButton::*;
    let mut screen = Screen::default();
    let mut take = |button, shift| screen.pointer(Panel::Orders, "精密齿轮", button, shift);
    assert_eq!(take(Primary, false), Some(Action::Command("collect", 100)));
    assert_eq!(take(Secondary, false), Some(Action::Command("collect", 50)));
    assert_eq!(take(Primary, true), Some(Action::Command("collect", 0)));
    assert_eq!(take(Middle, false), Some(Action::Open(Panel::Amount)));
    screen.view["stock"] = json!(23);
    assert_eq!(
        screen.click(Panel::Orders, "精密齿轮"),
        Some(Action::Command("collect", 23))
    );
    screen.view["links"] = json!(15);
    assert_eq!(screen.click(Panel::Orders, "精密齿轮"), None);
    screen.view["stock"] = json!(0);
    assert_eq!(
        screen.click(Panel::Orders, "精密齿轮"),
        Some(Action::Open(Panel::Amount))
    );
}

#[test]
fn amount_is_editable_and_submission_is_a_separate_click() {
    let mut screen = Screen::default();
    assert_eq!(
        screen.click(Panel::Orders, "制作"),
        Some(Action::Open(Panel::Amount))
    );
    screen.hud.quantity = "111".into();
    assert_eq!(screen.click(Panel::Amount, "下一步"), None);
    screen.hud.quantity = "100".into();
    assert_eq!(screen.click(Panel::Amount, "-100"), None);
    assert_eq!(screen.click(Panel::Amount, "+1,000"), None);
    assert_eq!(
        screen.click(Panel::Amount, "下一步"),
        Some(Action::Open(Panel::Confirm(1100)))
    );
    let panel = Panel::Confirm(1100);
    screen.plan = Some(json!({"units":1100,"eta_ms":1_200_000,"shortage":0}));
    assert_eq!(
        screen.click(panel, "修改数量"),
        Some(Action::Open(Panel::Amount))
    );
    assert_eq!(
        screen.click(panel, "开始制作"),
        Some(Action::Command("order", 1100))
    );
}

#[test]
fn enter_only_opens_the_plan_for_the_selected_quantity() {
    let mut screen = Screen::default();
    screen.hud.focus_amount = true;
    screen.frame(Panel::Amount, vec![], false);
    let enter = Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let action = screen
        .frame(Panel::Amount, vec![Event::Text("800".into()), enter], false)
        .0;
    assert_eq!(action, Some(Action::Open(Panel::Confirm(800))));
}

#[test]
fn blocked_order_can_queue_but_invalid_or_outdated_plan_cannot_submit() {
    let mut screen = Screen::default();
    let panel = Panel::Confirm(900);
    screen.plan = Some(json!({"units":900,"shortage":200,"blocked_reason":"raw_shortage"}));
    assert_eq!(
        screen.click(panel, "加入队列"),
        Some(Action::Command("order", 900))
    );
    screen.plan = Some(json!({"units":1000,"eta_ms":9000}));
    assert_eq!(screen.click(panel, "开始制作"), None);
    screen.plan = Some(json!({"error":"订单记录已满"}));
    assert_eq!(screen.click(panel, "开始制作"), None);
    screen.plan = None;
    assert_eq!(screen.click(panel, "开始制作"), None);
}
