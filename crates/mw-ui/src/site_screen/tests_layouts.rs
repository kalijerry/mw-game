//! 五大专题布局、分页/层切换、窄屏断点与三档外观单元测试。

use super::tests::click;
use super::tests_fixtures::{
    sample_bio, sample_blueprint, sample_essence, sample_power, sample_trade,
};
use crate::action::UiAction;
use crate::draw::{DrawCmd, DrawList, Rect};
use crate::input::UiEvent;
use crate::site_screen::{GeneralView, SiteLayout, SiteScreen, SiteView};
use crate::skin::Look;
use crate::ui_audio::UiSound;

#[test]
fn power_station_layout_isolates_danger_scram_and_dispatches_indices() {
    let (buttons, view) = sample_power();
    let mut s = SiteScreen::new((1024.0, 640.0), "发电站控制台".into(), vec![], buttons);
    s.set_view(SiteView::Power(view));
    assert_eq!(s.layout_kind(), SiteLayout::PowerStation);
    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    s.draw(&mut out);
    assert!(s.take_sounds().is_empty());
    let (scram_all, restart) = (s.button_rect(0), s.button_rect(2));
    assert!(
        scram_all.y > restart.bottom(),
        "停堆防护区应与普通机组按钮分离"
    );
    assert!(out.cmds.iter().any(|c| matches!(c, DrawCmd::Sector { .. })));
    assert_eq!(click(&mut s, scram_all), [UiAction::SitePress(0)]);
    assert_eq!(click(&mut s, restart), [UiAction::SitePress(2)]);
    let close_r = s.button_rect(3);
    assert_eq!(click(&mut s, close_r), [UiAction::Closed]);
}

#[test]
fn blueprint_layout_switches_layers_modes_and_renders_item_icons() {
    let (buttons, view) = sample_blueprint();
    let mut s = SiteScreen::new((1024.0, 640.0), "厂房蓝图".into(), vec![], buttons);
    s.set_view(SiteView::Blueprint(view));
    assert_eq!(s.layout_kind(), SiteLayout::Blueprint);
    assert_eq!(s.selected_layer(), 0);
    assert!(s.blueprint_single_layer());
    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    s.draw(&mut out);
    assert!(out.cmds.iter().any(|c| matches!(c, DrawCmd::Item { .. })));
    let left_w = ((s.rect.w - 2.0 * crate::theme::PAD - 8.0) * 0.56).floor();
    let next_r = Rect::new(
        s.rect.x + crate::theme::PAD + left_w - 28.0,
        s.rect.y + 40.0,
        22.0,
        20.0,
    );
    click(&mut s, next_r);
    assert_eq!(s.selected_layer(), 1);
    assert_eq!(s.take_sounds(), [UiSound::Click]);
    s.event(&UiEvent::Scroll(5));
    let mut out2 = DrawList::default();
    s.draw(&mut out2);
    let mut kept = SiteScreen::new(
        (1024.0, 640.0),
        "厂房蓝图".into(),
        vec![],
        vec!["一键搭建".into()],
    );
    kept.set_view(SiteView::Blueprint(sample_blueprint().1));
    kept.keep_pointer(&s);
    assert_eq!(kept.selected_layer(), 1);
}

#[test]
fn blueprint_compact_breakpoint_tabs_without_overlap() {
    let (buttons, view) = sample_blueprint();
    let mut s = SiteScreen::new((640.0, 360.0), "厂房蓝图".into(), vec![], buttons);
    s.set_view(SiteView::Blueprint(view));
    assert!(s.rect.w <= 640.0 && s.rect.h <= 360.0);
    assert_eq!(s.blueprint_tab(), 0);
    let tab_r = Rect::new(s.rect.x + s.rect.w * 0.72, s.rect.y + 44.0, 10.0, 10.0);
    click(&mut s, tab_r);
    assert_eq!(s.blueprint_tab(), 1);
    let mut out = DrawList::default();
    out.set_look(Look::Light);
    s.draw(&mut out);
    assert!(out.cmds.iter().any(|c| matches!(c, DrawCmd::Item { .. })));
    assert!(s.button_rect(0).bottom() < s.button_rect(3).y);
}

#[test]
fn trade_and_all_specialized_layouts_render_in_three_looks() {
    let (pb, pv) = sample_power();
    let (bb, bv) = sample_blueprint();
    let (fb, fv) = sample_bio();
    let (eb, ev) = sample_essence();
    let (tb, tv) = sample_trade();
    let cases = vec![
        (SiteView::Power(pv), pb),
        (SiteView::Blueprint(bv), bb),
        (SiteView::Bio(fv), fb),
        (SiteView::Essence(ev), eb),
        (SiteView::Trade(tv), tb),
        (
            SiteView::General(GeneralView::default()),
            vec!["1".into(); 9],
        ),
    ];
    for (view, buttons) in cases {
        for size in [(1280.0, 720.0), (640.0, 360.0)] {
            let mut s =
                SiteScreen::new(size, "标题".into(), vec!["键：值".into()], buttons.clone());
            let is_trade = matches!(view, SiteView::Trade(_));
            s.set_view(view.clone());
            assert!(s.rect.right() <= size.0 + 0.5 && s.rect.bottom() <= size.1 + 0.5);
            for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
                let mut out = DrawList::default();
                out.set_look(look);
                s.draw(&mut out);
                assert!(!out.cmds.is_empty());
                assert!(s.take_sounds().is_empty());
            }
            if is_trade {
                let (b0, b2) = (s.button_rect(0), s.button_rect(2));
                assert_eq!(click(&mut s, b0), [UiAction::SitePress(0)]);
                assert_eq!(click(&mut s, b2), [UiAction::SitePress(2)]);
            }
        }
    }
}

#[test]
fn general_puzzle_board_keeps_square_grid_and_focus() {
    let mut s = SiteScreen::new(
        (800.0, 600.0),
        "宝库数独板".into(),
        vec!["状态：进行中".into()],
        (0..9).map(|i| i.to_string()).collect(),
    );
    s.set_grid(9);
    assert_eq!(s.layout_kind(), SiteLayout::General);
    let r0 = s.button_rect(0);
    let r3 = s.button_rect(3);
    assert_eq!(r0.x, r3.x);
    assert!(r3.y > r0.bottom());
    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    s.draw(&mut out);
    assert!(!out.cmds.is_empty());
}

#[test]
fn power_compact_many_units_never_overlaps_danger_zone_and_scrolls() {
    use crate::machine::Tone;
    use crate::site_screen::{PowerUnitView, PowerView};
    let units: Vec<PowerUnitView> = (0..6)
        .map(|i| PowerUnitView {
            label: format!("unit_{i}"),
            status: "OFF".into(),
            tone: Tone::Waiting,
            detail: None,
            action_idx: Some(2 + i),
            danger_action: false,
        })
        .collect();
    let mut buttons = vec!["scram_all".into(), "scram_1".into()];
    buttons.extend((0..6).map(|i| format!("start_{i}")));
    let view = PowerView {
        output_label: "out".into(),
        output_value: "0 W".into(),
        load_ratio: 0.0,
        running_units: 0,
        total_units: 6,
        fault_units: 6,
        units,
        scram_all_idx: Some(0),
        scram_indices: vec![1],
        notes: Vec::new(),
    };
    let mut s = SiteScreen::new((640.0, 360.0), "station".into(), vec![], buttons);
    s.set_view(SiteView::Power(view));
    let scram_all = s.button_rect(0);
    let close_r = s.button_rect(8);
    assert!(scram_all.bottom() < close_r.y);
    for i in 2..8 {
        let r = s.button_rect(i);
        if r.w > 0.0 && r.h > 0.0 {
            assert!(
                r.bottom() <= scram_all.y,
                "unit btn {i} overlaps danger zone"
            );
        }
    }
    let hidden_last = s.button_rect(7);
    assert_eq!(
        hidden_last.w, 0.0,
        "offscreen unit button must not be hittable"
    );
    assert_eq!(click(&mut s, scram_all), [UiAction::SitePress(0)]);
    s.event(&UiEvent::Scroll(20));
    let revealed_last = s.button_rect(7);
    assert!(revealed_last.w > 0.0 && revealed_last.bottom() <= scram_all.y);
    assert_eq!(click(&mut s, revealed_last), [UiAction::SitePress(7)]);
    assert_eq!(click(&mut s, close_r), [UiAction::Closed]);
}

#[test]
fn trade_compact_many_offers_scrolls_and_never_steals_close() {
    use crate::site_screen::{TradeOfferView, TradeSide, TradeView};
    let offers: Vec<TradeOfferView> = (0..7)
        .map(|i| TradeOfferView {
            item: None,
            color: [160, 150, 120],
            name: format!("item_{i}"),
            count: 1,
            coins: 10 + i as u64,
            side: TradeSide::Sell,
            ready: true,
            sold_out: false,
            action_idx: i,
        })
        .collect();
    let buttons: Vec<String> = (0..7).map(|i| format!("offer_{i}")).collect();
    let view = TradeView {
        villager_name: "v".into(),
        profession: "p".into(),
        coins_label: "99".into(),
        coins_value: 99,
        offers,
    };
    let mut s = SiteScreen::new((640.0, 360.0), "trade".into(), vec![], buttons);
    s.set_view(SiteView::Trade(view));
    let close_r = s.button_rect(7);
    for i in 0..7 {
        let r = s.button_rect(i);
        if r.w > 0.0 && r.h > 0.0 {
            assert!(r.bottom() <= close_r.y, "offer {i} overlaps close button");
        }
    }
    assert_eq!(
        s.button_rect(6).w,
        0.0,
        "offscreen offer must not be hittable"
    );
    assert_eq!(click(&mut s, close_r), [UiAction::Closed]);
    s.event(&UiEvent::Scroll(20));
    let last_r = s.button_rect(6);
    assert!(last_r.w > 0.0 && last_r.bottom() <= close_r.y);
    assert_eq!(click(&mut s, last_r), [UiAction::SitePress(6)]);
}

#[test]
fn essence_page_shows_every_stat_and_gives_long_text_room() {
    let long = "7（在地上摆满一圈法阵刻线，半径 3、5、7）";
    let echo = "谐场回涌（半径 7 的法阵、2 药草束，储量回补四分之一）";
    let (_, mut view) = sample_essence();
    view.stats = (0..9)
        .map(|i| {
            (
                format!("读数{i}"),
                i.to_string(),
                crate::machine::Tone::Quiet,
            )
        })
        .collect();
    view.stats[1].1 = long.into();
    let label = "灌注速度（毫升/秒）";
    view.stats[2] = (label.into(), "25".into(), crate::machine::Tone::Quiet);
    let buttons: Vec<String> = ["存入", "生长", "润泽", "补谐", echo]
        .iter()
        .map(|b| (*b).to_owned())
        .collect();
    let mut s = SiteScreen::new((640.0, 400.0), "仪式祭台".into(), vec![], buttons);
    s.set_view(SiteView::Essence(view));
    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    s.draw(&mut out);
    let width_of = |want: &str| {
        out.cmds.iter().find_map(|c| match c {
            DrawCmd::Text {
                text, max_width, ..
            } if text == want => *max_width,
            _ => None,
        })
    };
    assert!([0, 1, 3, 8]
        .iter()
        .all(|i| width_of(&format!("读数{i}")).is_some()));
    for text in [long, echo, label] {
        assert!(width_of(text).unwrap() >= crate::widgets::text_width_at(text, 11.0));
    }
    assert!(s.button_rect(4).w > s.button_rect(2).w * 1.5);
    let last = s.button_rect(4);
    assert_eq!(click(&mut s, last), [UiAction::SitePress(4)]);
}
