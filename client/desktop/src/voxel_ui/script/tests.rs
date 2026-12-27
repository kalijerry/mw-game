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

fn source(unit: &str, bytes: usize) -> String {
    let prefix = "function accept(item) return true end\n--";
    let room = bytes - prefix.len();
    format!(
        "{prefix}{}{}",
        unit.repeat(room / unit.len()),
        " ".repeat(room % unit.len())
    )
}

#[test]
fn sandbox_boundary_alone_does_not_guarantee_delivery() {
    let items = items();
    for unit in ["x", "锭", "a锭", "🌱"] {
        for bytes in 4095..=4097 {
            let draft = source(unit, bytes);
            assert_eq!(draft.len(), bytes);
            let rule = format!("{SCRIPT_PREFIX}{draft}");
            assert_eq!(select_rule(&items, &rule).is_ok(), bytes <= 4096);
            let mut p = panel(None, &draft);
            assert!(!p.save(&items));
            assert_eq!(p.text, draft);
            assert!(p.out.is_none());
        }
    }
}

#[test]
fn full_command_boundary_preserves_drafts_and_allows_correction() {
    let items = items();
    for (exit, limit) in [
        (None, 4044),
        (Some(1), 4045),
        (Some(12), 4044),
        (Some(123), 4043),
    ] {
        for unit in ["x", "锭", "a锭", "🌱"] {
            let draft = source(unit, limit);
            let mut p = panel(exit, &draft);
            assert_eq!(p.source_limit(), limit);
            let spec = rule_item(exit, &format!("{SCRIPT_PREFIX}{draft}"));
            assert_eq!(spec.len() + 40, 4096);
            assert!(p.save(&items));
            assert_eq!(p.out.take().as_ref(), Some(&spec));
            assert!(!p.preview_items().is_empty());

            p.text.push('x');
            let (pos, _) = p.target.unwrap();
            assert!(!budget::command_fits(pos, format!("{spec}x")));
            assert!(!p.save(&items));
            assert_eq!(p.text, format!("{draft}x"));
            assert!(p.out.is_none());
            assert!(p.preview_items().is_empty());
            assert!(p.checked.is_none());

            p.text.pop();
            assert!(p.save(&items));
            assert_eq!(p.out, Some(spec));
            assert!(!p.preview_items().is_empty());
        }
    }
}

#[test]
fn size_error_takes_priority_until_the_broken_draft_fits() {
    let items = items();
    let mut p = panel(None, "function accept(item) return");
    let syntax = p.check(&items).unwrap_err();
    let broken = p.text.clone();
    let padding = p.source_limit() + 1 - broken.len();
    p.text.push_str(&" ".repeat(padding));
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
