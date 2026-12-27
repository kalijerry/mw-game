use super::*;

fn items() -> ItemRegistry {
    mw_play::default_items().unwrap().0
}

fn panel(exit: Option<u8>, text: &str) -> Panel {
    Panel {
        target: Some((BlockPos::new(1, 2, 3), exit)),
        text: text.into(),
        ..Panel::default()
    }
}

#[test]
fn the_template_passes_something_and_saves_as_a_script_rule() {
    let items = items();
    let mut p = panel(Some(1), TEMPLATE);
    assert!(matches!(p.check(&items), Ok(n) if n > 0));
    assert!(p.save(&items));
    assert_eq!(p.out, Some(rule_item(Some(1), &format!("lua:{TEMPLATE}"))));
}

#[test]
fn a_broken_script_is_reported_and_not_sent() {
    let items = items();
    let mut p = panel(None, "function accept(item) return");
    assert!(p.check(&items).is_err());
    assert!(!p.save(&items));
    assert_eq!(p.out, None);
}

#[test]
fn removing_clears_the_list_at_that_place() {
    let mut p = panel(None, "");
    p.remove();
    assert_eq!(p.out, Some(filter_item(&[])));
    let mut p = panel(Some(0), "");
    p.remove();
    assert_eq!(p.out, Some(list_item(0, &[])));
}

#[test]
fn valid_script_populates_bounded_matched_item_preview_list() {
    let items = items();
    let mut p = panel(Some(1), TEMPLATE);
    assert!(matches!(p.check(&items), Ok(n) if n > 0));
    assert!(!p.preview_items().is_empty());
    assert!(p.preview_items().len() <= 12);
    p.text = "function accept(item) return".into();
    assert!(p.check(&items).is_err());
    assert!(p.preview_items().is_empty());
}

#[test]
fn byte_boundaries_match_the_sandbox_and_preserve_the_draft() {
    let items = items();
    for unit in ["x", "锭", "a锭", "🌱"] {
        let prefix = "function accept(item) return true end\n--";
        let room = 4095 - prefix.len();
        let draft = format!(
            "{prefix}{}{}",
            unit.repeat(room / unit.len()),
            " ".repeat(room % unit.len())
        );
        let mut p = panel(Some(1), &draft);
        for bytes in 4095..=4097 {
            assert_eq!(p.text.len(), bytes);
            let rule = format!("{SCRIPT_PREFIX}{}", p.text);
            assert_eq!(select_rule(&items, &rule).is_ok(), bytes <= 4096);
            if bytes == 4097 {
                let before = p.text.clone();
                assert!(!p.save(&items));
                assert_eq!(p.text, before);
                assert!(p.out.is_none());
                assert!(p.preview_items().is_empty());
                assert!(p.checked.is_none());
                p.text.pop();
                assert!(p.save(&items));
                assert!(!p.preview_items().is_empty());
                let fixed = rule.strip_suffix('x').unwrap();
                assert_eq!(p.out, Some(rule_item(Some(1), fixed)));
            } else {
                assert!(p.save(&items));
                assert_eq!(p.out.take(), Some(rule_item(Some(1), &rule)));
                p.text.push('x');
            }
        }
    }
}

#[test]
fn size_error_takes_priority_until_the_broken_draft_fits() {
    let items = items();
    let mut p = panel(None, "function accept(item) return");
    let syntax = p.check(&items).unwrap_err();
    let broken = p.text.clone();
    p.text.push_str(&" ".repeat(4097 - broken.len()));
    let over = tr_args("ui.script.over_limit", &[("over", "1")]);
    assert_ne!(syntax, over);
    assert_eq!(p.check(&items), Err(over));
    p.text = broken;
    assert_eq!(p.check(&items), Err(syntax));
    assert!(!p.save(&items));
    assert!(p.out.is_none());
}

#[test]
fn narrow_editor_keeps_the_entire_paste() {
    let items = items();
    let mut p = panel(None, "");
    let ctx = egui::Context::default();
    let draft = format!("{}锭", "x".repeat(4096));
    let input = egui::RawInput {
        events: vec![egui::Event::Paste(draft.clone())],
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        ui.set_width(300.0);
        ui.memory_mut(|m| m.request_focus(egui::Id::new("filter_script_source")));
        let tokens = mw_ui::skin::Look::Classic.tokens();
        assert!(!p.draw_body(ui, &items, tokens, true, &mut Vec::new()));
        assert!(ui.min_rect().width() <= 301.0);
    });
    assert_eq!(p.text, draft);
    assert!(p.out.is_none());
}
