//! 流程图工控视觉统一与复杂产线（≥15 节点）悬停上下游高亮回归测试。

use std::rc::Rc;

use mw_items::flow::{FlowBook, Res};
use mw_items::{Inventory, ItemRegistry, ItemStack, Kind, Recipe, RecipeRegistry};

use super::draw::screen;
use super::FlowView;
use crate::draw::{Color, DrawCmd, DrawList};
use crate::input::UiEvent;
use crate::skin::Look;

fn chain_fixture(depth: usize) -> (ItemRegistry, Rc<FlowBook>, String) {
    let entries: Vec<String> = (0..depth)
        .map(|i| format!(r#"{{"key":"mat_{i}","name":"Mat {i}","category":"material"}}"#))
        .collect();
    let json = format!(r#"{{"items":[{}]}}"#, entries.join(","));
    let items = ItemRegistry::from_json(&json).unwrap();
    let mut recipes = RecipeRegistry::default();
    for i in 1..depth {
        let prev = items.id(&format!("mat_{}", i - 1)).unwrap();
        let cur = items.id(&format!("mat_{i}")).unwrap();
        recipes
            .add(Recipe {
                id: format!("mk_{i}"),
                station: "assembler".into(),
                kind: Kind::Process {
                    inputs: vec![ItemStack::new(prev, 2)],
                    time_ms: 500,
                    energy: 10,
                },
                output: ItemStack::new(cur, 1),
            })
            .unwrap();
    }
    let book = Rc::new(FlowBook::new(&items, &recipes, &[]));
    (items, book, format!("mat_{}", depth - 1))
}

#[test]
fn flow_view_uses_theme_tokens_and_polyline_wires_across_looks() {
    let old_back = Color(24, 25, 29, 250);
    let (items, book, top_key) = chain_fixture(16);
    let target = Res::Item(items.id(&top_key).unwrap());
    let inv = Inventory::new(36);
    let mut view = FlowView::new(book, &target, (1280.0, 720.0)).unwrap();
    view.all = true;
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        let mut out = DrawList {
            look,
            ..Default::default()
        };
        view.draw(&items, &inv, &mut out);
        assert!(
            out.cmds.iter().any(|c| matches!(
                c,
                DrawCmd::Fill { color, .. } | DrawCmd::FillRounded { color, .. }
                    if *color == look.tokens().surface_recessed
            )),
            "{look:?} should fill canvas with tokens.surface_recessed"
        );
        assert!(
            out.cmds.iter().all(|c| match c {
                DrawCmd::Fill { color, .. } | DrawCmd::FillRounded { color, .. } =>
                    *color != old_back,
                _ => true,
            }),
            "{look:?} must not emit legacy hardcoded BACK color"
        );
        assert!(
            out.cmds
                .iter()
                .any(|c| matches!(c, DrawCmd::Polyline { .. })),
            "{look:?} should render vector polyline wires"
        );
    }
}

#[test]
fn hovering_node_in_16_node_graph_highlights_neighbors_and_dims_others() {
    let (items, book, top_key) = chain_fixture(16);
    let target = Res::Item(items.id(&top_key).unwrap());
    let inv = Inventory::new(36);
    let mut view = FlowView::new(book, &target, (1280.0, 720.0)).unwrap();
    view.all = true;
    let scene = view.scene(&inv);
    assert!(scene.layout.cards.len() >= 15);
    let mid = scene.layout.cards[scene.layout.cards.len() / 2];
    let rect = screen(scene.camera, mid.1);
    view.event(
        &UiEvent::Move {
            x: rect.x + rect.w * 0.5,
            y: rect.y + rect.h * 0.5,
        },
        &inv,
    );
    let mut out = DrawList {
        look: Look::Dark,
        ..Default::default()
    };
    view.draw(&items, &inv, &mut out);
    let dimmed_wires = out
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Polyline { color, .. } if color.3 == 48))
        .count();
    let bright_wires = out
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Polyline { color, .. } if color.3 == 255))
        .count();
    assert!(dimmed_wires > 0, "unrelated wires should be dimmed");
    assert!(
        bright_wires >= 2,
        "direct upstream and downstream wires should stay highlighted"
    );
}
