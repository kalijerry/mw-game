use super::action::{ConnectMode, TitleAction};
use super::connect::ConnectPage;
use crate::draw::{DrawCmd, DrawList};
use crate::input::{Button, Key, UiEvent};

fn type_text(page: &mut ConnectPage, s: &str) {
    for c in s.chars() {
        page.event(&UiEvent::Char(c));
    }
}

fn texts(page: &ConnectPage) -> Vec<String> {
    let mut list = DrawList::default();
    page.draw(&mut list);
    list.cmds
        .into_iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn enter(password: &str, register: bool) -> TitleAction {
    TitleAction::ConnectServer {
        addr: "127.0.0.1".into(),
        room_code: String::new(),
        relay_addr: String::new(),
        name: "林间".into(),
        password: password.into(),
        invite: String::new(),
        register,
        mode: ConnectMode::Auto,
    }
}

fn click(page: &mut ConnectPage, r: crate::draw::Rect) {
    page.event(&UiEvent::Move {
        x: r.x + 5.0,
        y: r.y + 5.0,
    });
    page.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
}

#[test]
fn protocol_is_under_advanced_and_follows_the_server() {
    let mut p = ConnectPage::new((800.0, 600.0));
    p.remember("127.0.0.1", "林间");
    p.modes = vec![("127.0.0.1".into(), ConnectMode::Tcp)];
    p.reset();
    let mode_of = |p: &mut ConnectPage| match p.event(&UiEvent::Key(Key::Enter)).0.pop() {
        Some(TitleAction::ConnectServer { mode, .. }) => mode,
        other => panic!("{other:?}"),
    };
    assert_eq!(mode_of(&mut p), ConnectMode::Tcp);
    let [toggle, mode] = p.advanced_buttons();
    click(&mut p, mode);
    assert_eq!(mode_of(&mut p), ConnectMode::Auto);
    // 回到自动后按钮收起，要从“高级设置”打开才能再点。
    click(&mut p, mode);
    assert_eq!(mode_of(&mut p), ConnectMode::Auto);
    click(&mut p, toggle);
    click(&mut p, mode);
    assert_eq!(mode_of(&mut p), ConnectMode::Quic);
}

#[test]
fn login_page_masks_password_and_offers_register() {
    let mut p = ConnectPage::new((800.0, 600.0));
    assert!(p.event(&UiEvent::Key(Key::Enter)).0.is_empty());
    assert_eq!(p.error_key, Some("ui.title.connect_err_addr"));
    type_text(&mut p, "127.0.0.1");
    p.event(&UiEvent::Key(Key::Tab)); // 跳过房间码
    p.event(&UiEvent::Key(Key::Tab));
    type_text(&mut p, "林间");
    // 登录可以不填密码，注册要填。
    assert_eq!(p.event(&UiEvent::Key(Key::Enter)).0, [enter("", false)]);
    p.event(&UiEvent::Key(Key::Tab));
    type_text(&mut p, "secret-1");
    let shown = texts(&p);
    assert!(!shown.iter().any(|t| t.contains("secret")));
    assert!(shown.iter().any(|t| t.contains("********")));
    assert_eq!(
        p.event(&UiEvent::Key(Key::Enter)).0,
        [enter("secret-1", false)]
    );

    let register = p.buttons()[1];
    p.event(&UiEvent::Move {
        x: register.x + 5.0,
        y: register.y + 5.0,
    });
    let pressed = p.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(pressed.0, [enter("secret-1", true)]);
}

#[test]
fn remembered_account_enters_without_a_password() {
    let mut p = ConnectPage::new((800.0, 600.0));
    p.remember("127.0.0.1", "林间");
    p.reset();
    assert_eq!(p.event(&UiEvent::Key(Key::Enter)).0, [enter("", false)]);
    // 换了账号名就不能再用记住的登录。
    let name_rect = p.field_rect(2);
    click(&mut p, name_rect);
    type_text(&mut p, "x");
    assert!(!p.is_remembered());
}

#[test]
fn a_lan_world_is_one_click_once_the_name_is_filled() {
    let mut p = ConnectPage::new((800.0, 600.0));
    p.set_lan(vec![super::LanEntry {
        addr: "127.0.0.1".into(),
        label: "房主".into(),
    }]);
    let row = p.lan_row(0);
    assert!(row.right() <= 800.0);
    click(&mut p, row);
    assert_eq!(p.error_key, Some("ui.title.connect_err_name"));
    type_text(&mut p, "林间");
    p.event(&UiEvent::Move {
        x: row.x + 5.0,
        y: row.y + 5.0,
    });
    let pressed = p.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(pressed.0, [enter("", false)]);
}

#[test]
fn room_code_submits_with_quic_and_optional_relay() {
    let mut p = ConnectPage::new((800.0, 600.0));
    let room_rect = p.field_rect(1);
    click(&mut p, room_rect);
    type_text(&mut p, "ABCD-2345");
    let name_rect = p.field_rect(2);
    click(&mut p, name_rect);
    type_text(&mut p, "林间");
    let pass_rect = p.field_rect(3);
    click(&mut p, pass_rect);
    type_text(&mut p, "secret-1");
    let [toggle, _] = p.advanced_buttons();
    click(&mut p, toggle);
    let relay_rect = p.relay_rect();
    click(&mut p, relay_rect);
    type_text(&mut p, "127.0.0.1:4600");
    assert_eq!(
        p.event(&UiEvent::Key(Key::Enter)).0,
        [TitleAction::ConnectServer {
            addr: String::new(),
            room_code: "ABCD-2345".into(),
            relay_addr: "127.0.0.1:4600".into(),
            name: "林间".into(),
            password: "secret-1".into(),
            invite: String::new(),
            register: false,
            mode: ConnectMode::Quic,
        }]
    );
}

#[test]
fn privacy_mode_masks_addresses_without_changing_submit_or_lan_pick() {
    let mut p = ConnectPage::new((960.0, 640.0));
    p.fields[0] = "192.168.1.42:28080".into();
    p.fields[1] = "WXYZ-6789".into();
    p.fields[2] = "林间".into();
    p.advanced = true;
    p.relay = "203.0.113.5:4600".into();
    p.set_lan(vec![super::LanEntry {
        addr: "192.168.1.99:28080".into(),
        label: "局域网房".into(),
    }]);

    let mut list = DrawList::default();
    p.draw_with_privacy(&mut list, false, true);
    let shown: Vec<String> = list
        .cmds
        .into_iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert!(!shown.iter().any(|t| t.contains("192.168.1.42")));
    assert!(!shown.iter().any(|t| t.contains("WXYZ-6789")));
    assert!(!shown.iter().any(|t| t.contains("203.0.113.5")));
    assert!(!shown.iter().any(|t| t.contains("192.168.1.99")));
    assert!(shown.iter().any(|t| t == "••••••••"));
    assert!(shown
        .iter()
        .any(|t| t == &crate::i18n::tr("ui.privacy.hidden_addr")));

    // 点击隐私开关仅切换标志，底层地址字段保持原样。
    let btn = p.privacy_rect();
    click(&mut p, btn);
    assert!(p.privacy_toggled);
    let actions = p.submit(false);
    assert_eq!(
        actions,
        [TitleAction::ConnectServer {
            addr: "192.168.1.42:28080".into(),
            room_code: "WXYZ-6789".into(),
            relay_addr: "203.0.113.5:4600".into(),
            name: "林间".into(),
            password: String::new(),
            invite: String::new(),
            register: false,
            mode: ConnectMode::Quic,
        }]
    );
}
