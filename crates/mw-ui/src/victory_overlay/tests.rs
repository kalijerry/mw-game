//! `VictoryOverlay` 单元测试：验证三种路线渲染、键盘导航、点击返回动作与音效。

use super::*;
use crate::draw::DrawList;
use crate::input::{Button, Key, UiEvent};

fn sample(track: VictoryTrack) -> VictorySummary {
    VictorySummary {
        track,
        title: "跃迁门已激活".into(),
        summary: "工业主线闭环完成，可继续扩展巨构或查看致谢。".into(),
        stats: vec![
            VictoryStat {
                label: "激活时刻".into(),
                value: "10.0s".into(),
            },
            VictoryStat {
                label: "终局勋章".into(),
                value: "1 / 7".into(),
            },
        ],
        credits_label: Some("致谢".into()),
        continue_label: Some("继续游玩".into()),
        return_label: Some("返回主菜单".into()),
    }
}

#[test]
fn keyboard_and_pointer_dispatch_all_three_actions() {
    let mut overlay = VictoryOverlay::new((800.0, 600.0), sample(VictoryTrack::FactoryWarpGate));
    assert_eq!(
        overlay.event(&UiEvent::Key(Key::Enter)),
        Some(VictoryAction::ContinuePlay)
    );
    assert_eq!(overlay.event(&UiEvent::Key(Key::Left)), None);
    assert_eq!(
        overlay.event(&UiEvent::Key(Key::Enter)),
        Some(VictoryAction::OpenCredits)
    );
    assert_eq!(overlay.event(&UiEvent::Key(Key::Right)), None);
    assert_eq!(overlay.event(&UiEvent::Key(Key::Tab)), None);
    assert_eq!(
        overlay.event(&UiEvent::Key(Key::Enter)),
        Some(VictoryAction::ReturnTitle)
    );
    assert_eq!(
        overlay.event(&UiEvent::Key(Key::Escape)),
        Some(VictoryAction::ContinuePlay)
    );

    let rects = overlay.button_rects();
    for (rect, want) in rects.iter().zip(ACTIONS) {
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        assert_eq!(overlay.event(&UiEvent::Move { x: cx, y: cy }), None);
        assert_eq!(
            overlay.event(&UiEvent::Press {
                button: Button::Left,
                shift: false,
            }),
            Some(want)
        );
    }
    assert!(!overlay.take_sounds().is_empty());
}

#[test]
fn draws_cleanly_for_base_factory_and_pack_tracks() {
    for track in [
        VictoryTrack::BaseMainline,
        VictoryTrack::FactoryWarpGate,
        VictoryTrack::Pack("magic"),
    ] {
        let overlay = VictoryOverlay::new((640.0, 480.0), sample(track));
        let mut out = DrawList::default();
        overlay.draw(&mut out, false);
        assert!(out.cmds.len() >= 10);
        assert_eq!(overlay.data().track, track);
    }
}
