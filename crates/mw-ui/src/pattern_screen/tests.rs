use super::*;
use mw_items::{ItemStack, Kind};

fn items() -> ItemRegistry {
    let rows: Vec<String> = ["a", "b", "c"]
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","name":"{k}","category":"material"}}"#))
        .collect();
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, rows.join(","))).unwrap()
}

fn at(s: &mut PatternScreen, r: Rect, items: &ItemRegistry) {
    let ev = UiEvent::Move {
        x: r.x + 2.0,
        y: r.y + 2.0,
    };
    s.event(&ev, items);
}

fn press(s: &mut PatternScreen, items: &ItemRegistry) -> Vec<UiAction> {
    let ev = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    s.event(&ev, items)
}

#[test]
fn picked_item_goes_into_a_cell_and_the_wheel_sets_its_count() {
    let items = items();
    let mut s = PatternScreen::new((1280.0, 720.0), &items, PatternStatus::default());
    let r = s.mode_rect();
    at(&mut s, r, &items);
    press(&mut s, &items);
    assert!(s.cells().processing);
    let r = s.pick_rect(0);
    at(&mut s, r, &items);
    press(&mut s, &items);
    let r = s.input_rect(4);
    at(&mut s, r, &items);
    assert_eq!(press(&mut s, &items).len(), 1);
    s.event(&UiEvent::Scroll(-1), &items);
    assert_eq!(s.cells().inputs[4].unwrap().1, 2);
}

#[test]
fn a_looked_up_machine_recipe_fills_a_processing_pattern() {
    let items = items();
    let mut s = PatternScreen::new((1280.0, 720.0), &items, PatternStatus::default());
    let recipe = Recipe {
        id: "t".into(),
        station: "press".into(),
        kind: Kind::Process {
            inputs: vec![ItemStack::new(ItemId(1), 3)],
            time_ms: 100,
            energy: 1,
        },
        output: ItemStack::new(ItemId(2), 4),
    };
    s.fill_recipe(&recipe);
    assert!(s.cells().processing);
    assert_eq!(s.cells().inputs[0], Some((1, 3)));
    assert_eq!(s.cells().outputs[0], Some((2, 4)));
}

#[test]
fn write_sound_reflects_ready_state_and_mode_emits_tab() {
    use crate::draw::{DrawCmd, DrawList};
    use crate::skin::Look;
    let items = items();
    let mut s = PatternScreen::new((1280.0, 720.0), &items, PatternStatus::default());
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
    let write = s.write_rect();
    at(&mut s, write, &items);
    assert!(press(&mut s, &items).is_empty());
    assert_eq!(s.take_sounds(), vec![UiSound::Denied]);
    let mode = s.mode_rect();
    at(&mut s, mode, &items);
    press(&mut s, &items);
    assert_eq!(s.take_sounds(), vec![UiSound::Tab]);
    s.set_status(PatternStatus {
        result: Some((0, 1)),
        ..PatternStatus::default()
    });
    let mode = s.mode_rect();
    at(&mut s, mode, &items);
    press(&mut s, &items);
    s.take_sounds();
    s.set_status(PatternStatus {
        result: Some((0, 1)),
        ..PatternStatus::default()
    });
    at(&mut s, write, &items);
    assert_eq!(press(&mut s, &items).len(), 1);
    assert_eq!(s.take_sounds(), vec![UiSound::Click]);
}

#[test]
fn process_mode_encodes_over_nine_items_and_fluids_with_mouse_and_keyboard() {
    let rows: Vec<String> = (0..12)
        .map(|i| format!(r#"{{"key":"i{i:02}","name":"item_{i:02}","category":"material"}}"#))
        .collect();
    let items = ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, rows.join(","))).unwrap();
    let mut s = PatternScreen::new((1280.0, 720.0), &items, PatternStatus::default());
    s.set_fluids(vec!["water".into(), "steam".into(), "hydrogen".into()]);

    let mode = s.mode_rect();
    at(&mut s, mode, &items);
    press(&mut s, &items);
    assert!(s.cells().processing);

    // 摆满 3×3 九格，再往额外输入栏摆第 10、11 种料并滚轮改数量。
    for i in 0..9 {
        let pick = s.pick_rect(i);
        at(&mut s, pick, &items);
        press(&mut s, &items);
        let cell = s.input_rect(i);
        at(&mut s, cell, &items);
        press(&mut s, &items);
    }
    for extra in 0..2 {
        let pick = s.pick_rect(9 + extra);
        at(&mut s, pick, &items);
        press(&mut s, &items);
        let slot = s.extra_in_rect(extra);
        at(&mut s, slot, &items);
        press(&mut s, &items);
    }
    let e0 = s.extra_in_rect(0);
    at(&mut s, e0, &items);
    s.event(&UiEvent::Scroll(-1), &items);
    assert_eq!(s.cells().extra_inputs, vec![(9, 2), (10, 1)]);

    // 切到流体选择器，输入关键词筛选，把水摆进流体输入、蒸汽摆进流体输出，滚轮调毫升。
    let pmode = s.picker_mode_rect();
    at(&mut s, pmode, &items);
    press(&mut s, &items);
    assert!(s.picker_fluid());
    let sb = s.search_rect();
    at(&mut s, sb, &items);
    press(&mut s, &items);
    for c in "water".chars() {
        s.event(&UiEvent::Char(c), &items);
    }
    let p0 = s.pick_rect(0);
    at(&mut s, p0, &items);
    press(&mut s, &items);
    let fi0 = s.fluid_in_rect(0);
    at(&mut s, fi0, &items);
    press(&mut s, &items);
    s.event(&UiEvent::Scroll(-1), &items);
    assert_eq!(s.cells().fluid_inputs, vec![("water".into(), 1100)]);

    // 清空搜索挑蒸汽放流体输出。
    at(&mut s, sb, &items);
    press(&mut s, &items);
    for _ in 0..5 {
        s.event(&UiEvent::Key(Key::Backspace), &items);
    }
    for c in "steam".chars() {
        s.event(&UiEvent::Char(c), &items);
    }
    at(&mut s, p0, &items);
    press(&mut s, &items);
    let fo0 = s.fluid_out_rect(0);
    at(&mut s, fo0, &items);
    press(&mut s, &items);
    assert_eq!(s.cells().fluid_outputs, vec![("steam".into(), 1000)]);

    let write = s.write_rect();
    at(&mut s, write, &items);
    let actions = press(&mut s, &items);
    assert_eq!(actions.len(), 1);
    let UiAction::PatternWrite(written) = &actions[0] else {
        panic!("应发出 PatternWrite");
    };
    assert_eq!(written.inputs.iter().flatten().count(), 9);
    assert_eq!(written.extra_inputs, vec![(9, 2), (10, 1)]);
    assert_eq!(written.fluid_inputs, vec![("water".into(), 1100)]);
    assert_eq!(written.fluid_outputs, vec![("steam".into(), 1000)]);

    // 右键移除额外输入与流体输入。
    at(&mut s, e0, &items);
    s.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &items,
    );
    assert_eq!(s.cells().extra_inputs, vec![(10, 1)]);
    at(&mut s, fi0, &items);
    s.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &items,
    );
    assert!(s.cells().fluid_inputs.is_empty());
}

#[test]
fn fill_card_imports_fluid_recipe_with_over_nine_items() {
    use crate::recipe_window::{Card as RecipeCard, Cell as RecipeCell};
    let rows: Vec<String> = (0..12)
        .map(|i| format!(r#"{{"key":"i{i}","name":"item_{i}","category":"material"}}"#))
        .collect();
    let items = ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, rows.join(","))).unwrap();
    let mut s = PatternScreen::new((1280.0, 720.0), &items, PatternStatus::default());
    let mut inputs: Vec<RecipeCell> = (0..10)
        .map(|i| RecipeCell::Item {
            stack: ItemStack::new(ItemId(i), 2),
            missing: false,
        })
        .collect();
    inputs.push(RecipeCell::Fluid {
        key: "water".into(),
        ml: 500,
    });
    let card = RecipeCard {
        recipe: None,
        inputs,
        outputs: vec![
            RecipeCell::Item {
                stack: ItemStack::new(ItemId(10), 1),
                missing: false,
            },
            RecipeCell::Fluid {
                key: "steam".into(),
                ml: 300,
            },
        ],
        shapeless: false,
        process: Some((1000, 10)),
        craftable: None,
        from_nearby: false,
        min_tier: None,
        note: None,
        details: Vec::new(),
    };
    s.fill_card(&card);
    assert!(s.cells().processing);
    assert_eq!(s.cells().inputs.iter().flatten().count(), 9);
    assert_eq!(s.cells().extra_inputs, vec![(9, 2)]);
    assert_eq!(s.cells().fluid_inputs, vec![("water".into(), 500)]);
    assert_eq!(s.cells().outputs[0], Some((10, 1)));
    assert_eq!(s.cells().fluid_outputs, vec![("steam".into(), 300)]);
}
