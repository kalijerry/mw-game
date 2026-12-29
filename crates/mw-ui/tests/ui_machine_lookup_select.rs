//! 配方查询栏的“填入”（`+`）在加工机器窗口打开时直接选中对应配方。

use mw_items::{
    FluidRecipe, Inventory, ItemStack, Kind, PlayerInv, Recipe, RecipeRegistry, StationBook,
};
use mw_ui::machine::{GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::machine_recipe::{RecipeOption, RecipePick};
use mw_ui::{Button, Data, DrawList, Settings, Ui, UiEvent};
mod common;
use common::*;

struct RichMachine {
    spec: MachineSpec,
    inv: Inventory,
    options: Vec<RecipeOption>,
    current: Option<u32>,
    chosen: Vec<Option<u32>>,
}

impl MachineModel for RichMachine {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.inv
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }
    fn gauge(&self, _i: usize) -> (u64, u64) {
        (0, 1)
    }
    fn recipes(&self) -> Option<RecipePick> {
        Some(RecipePick {
            options: self.options.clone(),
            current: self.current,
            must_pick: false,
        })
    }
    fn choose_recipe(&mut self, choice: Option<u32>) {
        self.chosen.push(choice);
        self.current = choice;
    }
}

fn find_plus_tips(
    ui: &mut Ui,
    d: &Data,
    m: &mut RichMachine,
    p: &mut PlayerInv,
    tip: &str,
) -> Vec<(f32, f32)> {
    let dock = ui.dock_rect().unwrap();
    let mut hits = Vec::new();
    for y in (80..540).step_by(8) {
        for x in (40..dock.x as i32).step_by(8) {
            ui.event(
                &UiEvent::Move {
                    x: x as f32,
                    y: y as f32,
                },
                d,
                p,
                Some(m),
            );
            let mut list = DrawList::default();
            ui.draw_screen(d, p, Some(m), &mut list);
            if list.texts().any(|t| t == tip) {
                hits.push((x as f32, y as f32));
            }
        }
    }
    hits
}

fn press_at(
    ui: &mut Ui,
    d: &Data,
    m: &mut RichMachine,
    p: &mut PlayerInv,
    at: (f32, f32),
) -> Vec<mw_ui::UiAction> {
    ui.event(&UiEvent::Move { x: at.0, y: at.1 }, d, p, Some(m));
    ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        d,
        p,
        Some(m),
    )
}

#[test]
fn lookup_plus_selects_item_and_fluid_recipes_on_open_machine() {
    let w = world();
    let log = w.items.id("log").unwrap();
    let plank = w.items.id("plank").unwrap();
    let mut recipes = RecipeRegistry::default();
    // 下标 0：手搓配方（被 scope 过滤掉，用来验证匹配用的是全表下标）；
    // 下标 1：别的工位的配方（不应出现 `+`）；下标 2：本机可选配方。
    recipes
        .add(Recipe {
            id: "hand_skip".into(),
            station: "hand".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(log, 1)],
                time_ms: 500,
                energy: 0,
            },
            output: ItemStack::new(plank, 1),
        })
        .unwrap();
    recipes
        .add(Recipe {
            id: "other_station".into(),
            station: "crusher".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(log, 1)],
                time_ms: 1000,
                energy: 10,
            },
            output: ItemStack::new(plank, 1),
        })
        .unwrap();
    recipes
        .add(Recipe {
            id: "press_plank".into(),
            station: "press".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(log, 2)],
                time_ms: 1000,
                energy: 20,
            },
            output: ItemStack::new(plank, 3),
        })
        .unwrap();
    let d = Data {
        items: &w.items,
        recipes: &recipes,
    };
    let mut book = StationBook::default();
    book.add_station("press", 1);
    book.add_fluid(FluidRecipe {
        station: "press".into(),
        min_tier: 1,
        fluids_in: vec![("water".into(), 100)],
        fluids_out: vec![],
        items_in: vec![("log".into(), 1)],
        items_out: vec![("plank".into(), 1)],
        time_ms: 1000,
        energy: 20,
    });

    let mut ui = Ui::new((1400.0, 800.0), Settings::default());
    ui.enable_recipes();
    ui.register_stations(["crusher", "press"]);
    ui.set_station_book(book);
    let mut p = PlayerInv::new();
    let mut m = RichMachine {
        spec: MachineSpec {
            title: "压机".into(),
            height: 90.0,
            slots: vec![SlotSpec {
                x: 40.0,
                y: 6.0,
                role: SlotRole::Input,
            }],
            gauges: Vec::<GaugeSpec>::new(),
        },
        inv: Inventory::new(1),
        options: vec![
            RecipeOption {
                id: 2,
                label: "木板".into(),
                tip: String::new(),
                inputs: vec![(log, 2)],
                outputs: vec![(plank, 3)],
                fluid_inputs: vec![],
                fluid_outputs: vec![],
            },
            RecipeOption {
                id: 500,
                label: "湿压木板".into(),
                tip: String::new(),
                inputs: vec![(log, 1)],
                outputs: vec![(plank, 1)],
                fluid_inputs: vec![("water".into(), 100)],
                fluid_outputs: vec![],
            },
        ],
        current: None,
        chosen: Vec::new(),
    };
    ui.open_machine(&m, p.inv.len());
    let crusher_target = mw_ui::recipe_window::Target::Station {
        station: "crusher".into(),
    };
    let press_target = mw_ui::recipe_window::Target::Station {
        station: "press".into(),
    };

    // 不属于本机的工位页签不出现 `+`。
    ui.dock_mut().window.open(crusher_target);
    assert!(find_plus_tips(&mut ui, &d, &mut m, &mut p, "选为这台机器的配方").is_empty());

    // 本机页签有物品配方（id=1）和流体配方（id=500）两个 `+`。
    ui.dock_mut().window.open(press_target.clone());
    let hits = find_plus_tips(&mut ui, &d, &mut m, &mut p, "选为这台机器的配方");
    let top = *hits.iter().min_by_key(|&&(_, y)| y as i32).unwrap();
    let bottom = *hits.iter().max_by_key(|&&(_, y)| y as i32).unwrap();
    assert!(
        bottom.1 - top.1 > 80.0,
        "应找到上下两张卡的 + 按钮，实际 hits={hits:?}"
    );

    // 点第一张（物品配方，全表下标为 2；scope 过滤后下标变成 1，验证未错位）。
    let actions = press_at(&mut ui, &d, &mut m, &mut p, top);
    assert!(actions.is_empty(), "机器选配方不走 FillRecipe");
    assert_eq!(m.chosen, vec![Some(2)]);
    assert!(!ui.dock_mut().window.is_open(), "选完后收起配方窗");

    // 再次打开：已选卡提示变为“当前已选此配方”，点第二张（流体配方）切换过去。
    ui.dock_mut().window.open(press_target);
    assert!(!find_plus_tips(&mut ui, &d, &mut m, &mut p, "当前已选此配方").is_empty());
    let actions = press_at(&mut ui, &d, &mut m, &mut p, bottom);
    assert!(actions.is_empty());
    assert_eq!(m.chosen, vec![Some(2), Some(500)]);
}
