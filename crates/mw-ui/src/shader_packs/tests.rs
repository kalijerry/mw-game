//! 用鼠标点画出来的文字、用键盘走焦点，核对页面和授权框回传的意图。

mod fixtures;

use super::*;
use crate::draw::DrawCmd;
use crate::input::Key;
use crate::settings::picture::BUILTIN_PACK;
use fixtures::{host, library, Screen, SMALL};

/// 点列表里的示例包、切到二进制页签、打开授权框。
fn review(view: ShaderPackView) -> Screen {
    let mut sc = Screen::new(Some(view));
    let at = sc.find("示例光影").expect("列表里有示例包");
    sc.click_at(at);
    sc.click("shaderpack.tab.native");
    sc.click("shaderpack.button.review");
    assert!(sc.page.dialog.is_some());
    sc
}

#[test]
fn without_a_host_only_builtin_is_listed_and_import_is_disabled() {
    let mut sc = Screen::new(None);
    assert!(sc
        .find(&crate::i18n::tr("shaderpack.builtin.name"))
        .is_some());
    assert!(sc.shows(&crate::i18n::tr("shaderpack.no_host")));
    assert_eq!(sc.click("shaderpack.button.add"), PageOutcome::None);
    assert_eq!(sc.click("shaderpack.button.done"), PageOutcome::Back);
}

#[test]
fn a_missing_saved_pack_can_switch_back_to_builtin() {
    let mut sc = Screen::new(None);
    sc.s.select_pack("local:gone");
    assert!(sc.shows(&crate::i18n::tr("shaderpack.status.missing")));
    let at = sc
        .find(&crate::i18n::tr("shaderpack.builtin.name"))
        .expect("内置包");
    sc.click_at(at);
    assert_eq!(sc.click("shaderpack.button.use"), PageOutcome::Changed);
    assert_eq!(sc.s.shader_pack, BUILTIN_PACK);
}

#[test]
fn add_and_refresh_go_to_the_host() {
    let mut sc = Screen::new(Some(host(library())));
    assert_eq!(
        sc.click("shaderpack.button.add"),
        PageOutcome::Intent(PackIntent::Add)
    );
    assert_eq!(
        sc.click("shaderpack.button.refresh"),
        PageOutcome::Intent(PackIntent::Refresh)
    );
}

#[test]
fn the_dialog_lists_every_file_and_the_risk() {
    let mut sc = review(host(library()));
    let mut seen = String::new();
    for _ in 0..60 {
        for c in &sc.drawn().cmds {
            if let DrawCmd::Text { text, .. } = c {
                seen.push_str(text);
            }
        }
        sc.key(Key::Down);
    }
    for part in [
        "bin/sample_sky.dll",
        "bin/dep.dll",
        "4096",
        "D:/packs/sample",
    ] {
        assert!(seen.contains(part), "授权框里缺 {part}");
    }
    assert!(seen.contains(&crate::i18n::tr("shaderpack.publisher.unsigned")));
}

#[test]
fn enter_on_a_fresh_dialog_denies_and_escape_says_nothing() {
    let mut sc = review(host(library()));
    assert_eq!(
        sc.key(Key::Enter),
        PageOutcome::Intent(PackIntent::Deny {
            use_basic: false,
            pack: "local:sample".into(),
            library: "bin/sample_sky.dll".into()
        })
    );
    let mut sc = review(host(library()));
    assert_eq!(sc.key(Key::Escape), PageOutcome::None);
    assert!(sc.page.dialog.is_none());
}

#[test]
fn grants_carry_the_digest_and_scope() {
    for (label, scope) in [
        ("shaderpack.choice.session", GrantScope::Session),
        ("shaderpack.choice.remember", GrantScope::Remember),
    ] {
        let mut sc = review(host(library()));
        assert_eq!(
            sc.click(label),
            PageOutcome::Intent(PackIntent::Grant {
                pack: "local:sample".into(),
                library: "bin/sample_sky.dll".into(),
                digest: "d1".into(),
                scope,
                after: None,
            })
        );
    }
    // 键盘走到第二个按钮再确认。
    let mut sc = review(host(library()));
    sc.key(Key::Right);
    assert!(matches!(
        sc.key(Key::Enter),
        PageOutcome::Intent(PackIntent::Grant {
            scope: GrantScope::Session,
            ..
        })
    ));
}

#[test]
fn a_second_click_on_the_same_spot_never_allows() {
    let mut sc = review(host(library()));
    let at = sc
        .find(&crate::i18n::tr("shaderpack.choice.remember"))
        .expect("按钮");
    if let Some(d) = sc.page.dialog.as_mut() {
        d.opened_at = Some(at);
    }
    assert_eq!(sc.click_at(at), PageOutcome::None);
    assert!(sc.page.dialog.is_some());
}

#[test]
fn invalid_or_blocked_passes_cannot_be_allowed() {
    let mut invalid = library();
    invalid.publisher = Publisher::Invalid;
    let mut blocked = library();
    blocked.blocked = Some("摘要不符".into());
    for p in [invalid, blocked] {
        let mut sc = review(host(p));
        assert!(sc
            .find(&crate::i18n::tr("shaderpack.choice.remember"))
            .is_none());
        assert!(sc
            .find(&crate::i18n::tr("shaderpack.choice.session"))
            .is_none());
        assert_eq!(sc.key(Key::Enter), PageOutcome::None);
        assert!(sc.page.dialog.is_none());
    }
}

#[test]
fn changed_files_close_the_open_dialog() {
    let mut sc = review(host(library()));
    let mut newer = library();
    newer.digest = "d2".into();
    sc.page.set_view(host(newer));
    assert!(sc.page.dialog.is_none());
    assert!(sc.shows(&crate::i18n::tr("shaderpack.note.changed")));
}

#[test]
fn remembered_grants_can_be_revoked() {
    let mut p = library();
    p.grant = GrantState::Remembered;
    let mut sc = Screen::new(Some(host(p)));
    sc.click("shaderpack.tab.native");
    assert_eq!(
        sc.click("shaderpack.button.revoke"),
        PageOutcome::Intent(PackIntent::Revoke {
            pack: "local:sample".into(),
            file: Some("bin/sample_sky.dll".into())
        })
    );
}

#[test]
fn narrow_windows_go_from_list_to_detail_and_back() {
    let mut sc = Screen::new(Some(host(library())));
    sc.size = SMALL;
    assert!(sc.find(&crate::i18n::tr("shaderpack.tab.native")).is_none());
    let at = sc.find("示例光影").expect("列表");
    sc.click_at(at);
    assert!(sc.find(&crate::i18n::tr("shaderpack.tab.native")).is_some());
    assert_eq!(sc.key(Key::Escape), PageOutcome::None);
    assert!(sc.find(&crate::i18n::tr("shaderpack.tab.native")).is_none());
    assert_eq!(sc.key(Key::Escape), PageOutcome::Back);
}

#[test]
fn the_keyboard_reaches_the_review_button() {
    let mut sc = Screen::new(Some(host(library())));
    sc.size = SMALL;
    let at = sc.find("示例光影").expect("列表");
    sc.click_at(at);
    sc.click("shaderpack.tab.native");
    for _ in 0..40 {
        sc.key(Key::Down);
        if matches!(sc.page.focus, Some(Target::Review(_))) {
            break;
        }
    }
    sc.key(Key::Enter);
    assert!(sc.page.dialog.is_some());
}

#[test]
fn a_shared_dependency_is_marked_and_can_be_revoked_alone() {
    let mut l = library();
    l.files[1].allowed = true;
    l.files[1].shared_with = vec!["bin/other.dll".into()];
    let mut sc = Screen::new(Some(host(l)));
    sc.click("shaderpack.tab.native");
    let label = crate::i18n::tr_args("shaderpack.button.revoke_file", &[("file", "bin/dep.dll")]);
    let at = sc.find(&label).expect("撤销依赖");
    assert_eq!(
        sc.click_at(at),
        PageOutcome::Intent(PackIntent::Revoke {
            pack: "local:sample".into(),
            file: Some("bin/dep.dll".into())
        })
    );
}
