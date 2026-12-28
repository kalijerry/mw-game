//! S08a 机器工控界面集成测试：工艺流向条、`reduced_motion`、竖直流体液柱、多批次、7 档进汽阀、
//! 分段储能条与配方模糊搜索。

use mw_items::{Inventory, PlayerInv};
use mw_ui::draw::Color;
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec, Tone};
use mw_ui::machine_recipe::{RecipeOption, RecipePick};
use mw_ui::machine_valve::ValveSetting;
use mw_ui::skin::Look;
use mw_ui::{Button, Data, DrawCmd, DrawList, IconKind, Rect, Screen, Settings, Ui, UiEvent};
mod common;
use common::*;

struct ConsoleMachine {
    spec: MachineSpec,
    inv: Inventory,
    tone: Tone,
    batches: usize,
    storage: bool,
    flow: Option<i64>,
    valve: Option<ValveSetting>,
    recipes: Option<RecipePick>,
    rows: Vec<String>,
}

impl MachineModel for ConsoleMachine {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.inv
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }
    fn gauge(&self, i: usize) -> (u64, u64) {
        match i {
            0 => (600, 1000),
            1 => (80, 100),
            _ => (3500, 8000),
        }
    }
    fn status(&self) -> Option<String> {
        Some("运转中".into())
    }
    fn tone(&self) -> Tone {
        self.tone
    }
    fn readout(&self) -> Option<String> {
        Some("1.0 秒 · 60/分 · 30 W".into())
    }
    fn active_batches(&self) -> usize {
        self.batches
    }
    fn is_storage(&self) -> bool {
        self.storage
    }
    fn power_flow(&self) -> Option<i64> {
        self.flow
    }
    fn valve(&self) -> Option<ValveSetting> {
        self.valve
    }
    fn recipes(&self) -> Option<RecipePick> {
        self.recipes.clone()
    }
    fn rows(&self) -> &[String] {
        &self.rows
    }
}

fn rich_machine() -> ConsoleMachine {
    ConsoleMachine {
        spec: MachineSpec {
            title: "精炼机".into(),
            height: 90.0,
            slots: vec![SlotSpec {
                x: 40.0,
                y: 6.0,
                role: SlotRole::Input,
            }],
            gauges: vec![
                GaugeSpec {
                    rect: Rect::new(136.0, 30.0, 80.0, 10.0),
                    kind: GaugeKind::Progress,
                    label: "进度".into(),
                },
                GaugeSpec {
                    rect: Rect::new(10.0, 6.0, 12.0, 78.0),
                    kind: GaugeKind::Energy,
                    label: "供电".into(),
                },
                GaugeSpec {
                    rect: Rect::new(314.0, 6.0, 14.0, 78.0),
                    kind: GaugeKind::Fluid(Color::rgb(0x4aa3e8)),
                    label: "出液槽 1".into(),
                },
            ],
        },
        inv: Inventory::new(1),
        tone: Tone::Running,
        batches: 3,
        storage: false,
        flow: None,
        valve: Some(ValveSetting {
            now: 250,
            default: 200,
            max: 300,
        }),
        recipes: None,
        rows: Vec::new(),
    }
}

#[test]
fn machine_console_draws_flow_fluid_batches_valve_and_respects_reduced_motion() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut m = rich_machine();
    let mut p = PlayerInv::new();

    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_machine(&m, p.inv.len());
    let mut a = DrawList::default();
    ui.draw(&d, &p, Some(&m), &mut a);
    assert!(a.texts().any(|t| t == "×3"), "应渲染多批次指示 ×3");
    assert!(
        a.cmds.iter().any(|c| matches!(c, DrawCmd::Polyline { .. })),
        "应渲染工艺流向箭纹"
    );
    ui.event(&UiEvent::Tick { dt: 0.25 }, &d, &mut p, Some(&mut m));
    let mut b = DrawList::default();
    ui.draw(&d, &p, Some(&m), &mut b);
    assert_ne!(a.cmds, b.cmds, "正常模式下 Tick 应推进工艺箭流相位");

    let mut reduced_cfg = Settings::default();
    reduced_cfg.accessibility.reduced_motion = true;
    let mut ui_r = Ui::new(SIZE, reduced_cfg);
    ui_r.open_machine(&m, p.inv.len());
    let mut r1 = DrawList::default();
    ui_r.draw(&d, &p, Some(&m), &mut r1);
    ui_r.event(&UiEvent::Tick { dt: 0.25 }, &d, &mut p, Some(&mut m));
    let mut r2 = DrawList::default();
    ui_r.draw(&d, &p, Some(&m), &mut r2);
    assert_eq!(r1.cmds, r2.cmds, "开启减弱动态效果后应静态呈现");

    m.storage = true;
    m.flow = Some(45);
    m.rows = vec!["电量：600 / 1000".into(), "充入：+45 W".into()];
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        let mut out = DrawList::default();
        out.set_look(look);
        let Screen::Machine(s) = &ui.screen else {
            panic!()
        };
        s.draw(&d, &p, &m, &mut out);
        assert!(out.texts().any(|t| t == "+45"), "应绘制净充入方向箭标");
        assert!(out.cmds.iter().any(|c| matches!(
            c,
            DrawCmd::Icon {
                kind: IconKind::ArrowUp,
                ..
            }
        )));
    }
}

#[test]
fn machine_recipe_picker_supports_fuzzy_search_filter() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut m = rich_machine();
    m.valve = None;
    m.recipes = Some(RecipePick {
        must_pick: false,
        options: vec![
            RecipeOption {
                id: 1,
                label: "铁锭".into(),
                tip: "铁矿 → 铁锭".into(),
                inputs: vec![],
                outputs: vec![],
                fluid_inputs: vec![],
                fluid_outputs: vec![],
            },
            RecipeOption {
                id: 2,
                label: "铜齿轮".into(),
                tip: "铜锭 → 铜齿轮".into(),
                inputs: vec![],
                outputs: vec![],
                fluid_inputs: vec![],
                fluid_outputs: vec![],
            },
        ],
        current: None,
    });
    let mut p = PlayerInv::new();
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_machine(&m, p.inv.len());
    let Screen::Machine(s) = &ui.screen else {
        panic!()
    };
    let slot = s.panel.slots[0].0;
    let (bx, by) = (slot.x - 40.0 + 130.0 + 46.0, slot.y - 6.0 + 58.0 + 11.0);
    ui.event(&UiEvent::Move { x: bx, y: by }, &d, &mut p, Some(&mut m));
    ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
        Some(&mut m),
    );
    ui.event(&UiEvent::Char('铜'), &d, &mut p, Some(&mut m));
    let mut out = DrawList::default();
    ui.draw(&d, &p, Some(&m), &mut out);
    assert!(out.texts().any(|t| t == "铜齿轮"));
    assert!(
        !out.texts().any(|t| t == "铁锭"),
        "模糊搜索应过滤非匹配配方"
    );
}
