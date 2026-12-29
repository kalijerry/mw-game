//! 村民交易专题视图布局与无障碍一键补料快捷交易按钮交互测试。

use super::tests::click;
use super::{SiteScreen, SiteView};
use crate::action::UiAction;
use crate::input::{Key, UiEvent};
use crate::site_screen::{TradeOfferView, TradeSide, TradeView};

fn sample_view(count: usize) -> (Vec<String>, TradeView) {
    let offers: Vec<TradeOfferView> = (0..count)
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
            tier: 1,
            remaining: 4,
            daily_limit: 4,
            discount_permille: if i == 0 { -200 } else { 0 },
            predictable: i == 0,
            meta_label: None,
            quick_lots: 2,
            quick_action_idx: Some(count + i),
        })
        .collect();
    let buttons: Vec<String> = (0..count * 2).map(|i| format!("btn_{i}")).collect();
    let view = TradeView {
        villager_name: "v".into(),
        profession: "p".into(),
        coins_label: "99".into(),
        coins_value: 99,
        tier_label: "Novice".into(),
        cured_stacks: 1,
        hero_active: true,
        offers,
    };
    (buttons, view)
}

#[test]
fn trade_compact_many_offers_scrolls_and_never_steals_close() {
    let (buttons, view) = sample_view(7);
    let mut s = SiteScreen::new((640.0, 360.0), "trade".into(), vec![], buttons);
    s.set_view(SiteView::Trade(view));
    let close_r = s.button_rect(14);
    for i in 0..14 {
        let r = s.button_rect(i);
        if r.w > 0.0 && r.h > 0.0 {
            assert!(r.bottom() <= close_r.y, "button {i} overlaps close button");
        }
    }
    assert_eq!(
        s.button_rect(6).w,
        0.0,
        "offscreen offer must not be hittable"
    );
    assert_eq!(
        s.button_rect(13).w,
        0.0,
        "offscreen quick button must not be hittable"
    );
    assert_eq!(click(&mut s, close_r), [UiAction::Closed]);
    s.event(&UiEvent::Scroll(20));
    let last_r = s.button_rect(6);
    let last_quick_r = s.button_rect(13);
    assert!(last_r.w > 0.0 && last_r.bottom() <= close_r.y);
    assert!(last_quick_r.w > 0.0 && last_quick_r.bottom() <= close_r.y);
    assert_eq!(click(&mut s, last_quick_r), [UiAction::SitePress(13)]);
    assert_eq!(click(&mut s, last_r), [UiAction::SitePress(6)]);
}

#[test]
fn trade_quick_button_wins_hit_test_and_supports_keyboard() {
    let (buttons, view) = sample_view(1);
    let mut s = SiteScreen::new((800.0, 600.0), "trade".into(), vec![], buttons);
    s.set_view(SiteView::Trade(view));
    let quick_r = s.button_rect(1);
    let card_r = s.button_rect(0);
    assert!(card_r.contains(quick_r.x + 2.0, quick_r.y + 2.0));
    assert_eq!(click(&mut s, quick_r), [UiAction::SitePress(1)]);
    // Tab 切到下一项后再 Enter 可触发。
    s.event(&UiEvent::Key(Key::Left));
    assert_eq!(s.event(&UiEvent::Key(Key::Enter)), [UiAction::SitePress(0)]);
}
