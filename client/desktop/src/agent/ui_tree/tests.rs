//! `ui_tree` 单元测试：验证 `mw-ui` 语义提示映射、`egui` `AccessKit` 解析与插件采集。

use super::*;
use egui::accesskit::{
    Action as AkAction, Node as AkNode, NodeId, Rect as AkRect, Role as AkRole, Toggled, Tree,
    TreeId, TreeUpdate,
};
use mw_ui::draw::{DrawList, Rect};

#[test]
fn maps_mw_ui_hints_without_color_heuristics() {
    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    let mut btn = UiNodeHint::new(
        HintRole::Button,
        "开始游戏",
        Rect::new(10.0, 20.0, 120.0, 32.0),
    );
    btn.enabled = false;
    btn.focused = true;
    btn.hovered = true;
    btn.actions.push("click".to_string());
    list.hint(|| btn);
    let mut toggle = UiNodeHint::new(HintRole::Toggle, "静音", Rect::new(10.0, 60.0, 36.0, 20.0));
    toggle.checked = Some(true);
    list.hint(|| toggle);

    let nodes = nodes_from_draw_list(&list, 2.0);
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].role, UiRole::Button);
    assert_eq!(nodes[0].source, UiSource::MwUi);
    assert_eq!(nodes[0].label, "开始游戏");
    assert!(!nodes[0].enabled);
    assert!(nodes[0].focused);
    assert_eq!(
        nodes[0].bounds,
        Some(UiRect {
            x: 20.0,
            y: 40.0,
            w: 240.0,
            h: 64.0
        })
    );
    assert_eq!(nodes[1].role, UiRole::Toggle);
    assert_eq!(nodes[1].checked, Some(true));
}

#[test]
fn parses_accesskit_update_roles_state_scroll_tooltip_and_hover() {
    let root = NodeId(0);
    let btn_id = NodeId(1);
    let chk_id = NodeId(2);
    let scroll_id = NodeId(3);

    let mut root_node = AkNode::new(AkRole::Window);
    root_node.set_children(vec![btn_id, chk_id, scroll_id]);

    let mut btn = AkNode::new(AkRole::Button);
    btn.set_label("确认");
    btn.set_bounds(AkRect::new(50.0, 60.0, 150.0, 90.0));
    btn.set_tooltip("提交当前表单");
    btn.add_action(AkAction::Click);

    let mut chk = AkNode::new(AkRole::CheckBox);
    chk.set_label("只读");
    chk.set_bounds(AkRect::new(50.0, 100.0, 120.0, 120.0));
    chk.set_toggled(Toggled::True);
    chk.set_disabled();

    let mut sc = AkNode::new(AkRole::ScrollView);
    sc.set_bounds(AkRect::new(10.0, 10.0, 300.0, 200.0));
    sc.set_scroll_x(4.0);
    sc.set_scroll_y(42.0);
    sc.add_action(AkAction::ScrollDown);

    let update = TreeUpdate {
        nodes: vec![
            (root, root_node),
            (btn_id, btn),
            (chk_id, chk),
            (scroll_id, sc),
        ],
        tree: Some(Tree::new(root)),
        tree_id: TreeId::ROOT,
        focus: btn_id,
    };
    let (nodes, elems) = parse_accesskit_update(&update, Some([80.0, 75.0]));
    assert_eq!(nodes.len(), 3);
    assert_eq!(elems.len(), 3);

    assert_eq!(nodes[0].role, UiRole::Button);
    assert_eq!(nodes[0].source, UiSource::EguiAccessKit);
    assert!(nodes[0].focused);
    assert!(elems[0].hovered);
    assert_eq!(elems[0].tooltip.as_deref(), Some("提交当前表单"));
    assert_eq!(elems[0].actions, vec!["click"]);

    assert_eq!(nodes[1].role, UiRole::Toggle);
    assert!(!nodes[1].enabled);
    assert_eq!(nodes[1].checked, Some(true));
    assert!(!elems[1].hovered);

    assert_eq!(nodes[2].role, UiRole::Panel);
    assert_eq!(elems[2].scroll, Some([4.0, 42.0]));
    assert_eq!(elems[2].actions, vec!["scroll"]);
}

#[test]
fn accesskit_tap_plugin_captures_real_egui_button() {
    clear_egui();
    let ctx = egui::Context::default();
    ctx.add_plugin(AccessKitTapPlugin { pointer: None });
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(400.0, 300.0),
        )),
        ..Default::default()
    };
    let _ = ctx.run_ui(raw.clone(), |ui| {
        let _ = ui.button("发送消息");
    });
    let out = ctx.run_ui(raw, |ui| {
        let _ = ui.button("发送消息");
    });
    assert!(out.platform_output.accesskit_update.is_some());
    let (nodes, _) =
        parse_accesskit_update(out.platform_output.accesskit_update.as_ref().unwrap(), None);
    assert!(nodes
        .iter()
        .any(|n| n.role == UiRole::Button && n.label == "发送消息"));
}

#[test]
fn maps_labeled_tab_toggle_label_and_slot_hints_without_empty_labels() {
    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    list.hint(|| {
        let mut h = UiNodeHint::new(
            HintRole::Tab,
            "稳定（单线程）",
            Rect::new(0.0, 0.0, 120.0, 28.0),
        );
        h.checked = Some(true);
        h.actions.push("click".to_string());
        h
    });
    list.hint(|| {
        let mut h = UiNodeHint::new(HintRole::Toggle, "工厂", Rect::new(0.0, 36.0, 100.0, 30.0));
        h.checked = Some(true);
        h.value = Some("启用".to_string());
        h
    });
    list.hint(|| {
        UiNodeHint::new(
            HintRole::Label,
            "v0.1 · wgpu",
            Rect::new(200.0, 0.0, 90.0, 20.0),
        )
    });
    list.hint(|| {
        let mut h = UiNodeHint::new(
            HintRole::Slot,
            "快捷栏 1：原木",
            Rect::new(0.0, 80.0, 36.0, 36.0),
        );
        h.value = Some("7".to_string());
        h
    });

    let nodes = nodes_from_draw_list(&list, 1.0);
    assert_eq!(nodes.len(), 4);
    assert!(nodes.iter().all(|n| !n.label.is_empty()));
    assert_eq!(nodes[0].role, UiRole::Tab);
    assert_eq!(nodes[0].checked, Some(true));
    assert_eq!(nodes[1].role, UiRole::Toggle);
    assert_eq!(nodes[1].value.as_deref(), Some("启用"));
    assert_eq!(nodes[2].role, UiRole::Label);
    assert_eq!(nodes[3].role, UiRole::Slot);
    assert_eq!(nodes[3].value.as_deref(), Some("7"));
}
