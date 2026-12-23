use super::*;
use mw_audio::{Channel, Sound, Space};

fn test_play(key: &str) -> Play {
    Play {
        sound: Some(Sound::Rain),
        id: format!("base:{key}"),
        key: key.to_string(),
        channel: Channel::Ambient,
        file: Some("rain.wav".to_string()),
        at: None,
        volume: 0.5,
        pitch: 1.0,
        space: Space::default(),
    }
}

#[test]
fn title_loading_and_idle_never_report_sustained_silence() {
    for ctx in [
        AudioContext::Title,
        AudioContext::Loading,
        AudioContext::Idle,
    ] {
        let mut state = AnomalyState::default();
        state.set_context(ctx);
        for tick in 0..60 {
            state.advance_ms(tick, 1_000, false);
        }
        let (_, summary, items) = state.since(0, 16);
        assert!(items.is_empty(), "ctx={ctx:?} 不应误报: {items:?}");
        assert_eq!(summary["expected_silent_ms"], 0);
        assert_eq!(summary["audio_context"], ctx.as_str());
    }
}

#[test]
fn active_expected_alerts_on_silence_and_resets_on_audible_or_non_expected() {
    let mut state = AnomalyState::default();
    state.set_context(AudioContext::ActiveExpected);
    state.advance_ms(1, (SUSTAINED_SILENCE_MS - 1) as u32, false);
    assert!(state.since(0, 8).2.is_empty());

    state.advance_ms(2, 1, false);
    let (_, summary, items) = state.since(0, 8);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["code"], "sustained_silence");
    assert_eq!(items[0]["detail"]["audio_context"], "active_expected");
    assert_eq!(
        items[0]["detail"]["expected_silent_ms"],
        SUSTAINED_SILENCE_MS
    );
    assert_eq!(summary["expected_silent_ms"], SUSTAINED_SILENCE_MS);

    // 静音播放不重置持续静音计时，继续超时应再报一条。
    state.on_play(3, &test_play("rain"), 0.0, true);
    state.advance_ms(4, SUSTAINED_SILENCE_MS as u32, false);
    assert_eq!(state.since(0, 8).2.len(), 2);

    // 可听播放应清零预期静音计时。
    state.on_play(5, &test_play("rain"), 0.5, false);
    state.advance_ms(6, (SUSTAINED_SILENCE_MS - 1) as u32, false);
    assert_eq!(state.since(0, 8).2.len(), 2);

    // 切回非期待播上下文时清零，再次进入不会沿用旧累计时长。
    state.set_context(AudioContext::Idle);
    state.advance_ms(7, (SUSTAINED_SILENCE_MS * 2) as u32, false);
    assert_eq!(state.since(0, 8).2.len(), 2);
    assert_eq!(state.since(0, 8).1["expected_silent_ms"], 0);

    state.set_context(AudioContext::ActiveExpected);
    state.advance_ms(8, (SUSTAINED_SILENCE_MS - 1) as u32, false);
    assert_eq!(state.since(0, 8).2.len(), 2);
}

#[test]
fn non_gameplay_tick_context_clears_active_silence_streak() {
    use crate::sfx::{Sfx, Silent};
    use mw_audio::SoundTable;

    let tap = crate::sfx::tap::TapHandle::new(16);
    let mut sfx = Sfx::new(SoundTable::default(), Box::new(Silent));
    sfx.attach_tap_for_test(tap.clone());
    let mixer = mw_audio::Mixer::new(SoundTable::default());

    tap.set_context(AudioContext::ActiveExpected);
    tap.advance_ms((SUSTAINED_SILENCE_MS - 100) as u32, &mixer);
    sfx.tick_ctx(20_000, AudioContext::Title);
    sfx.tick_ctx(20_000, AudioContext::Loading);
    sfx.tick_ui(20_000);

    let (_, summary, items) = tap.anomalies_since(0, 16);
    assert!(items.is_empty(), "非游玩场景不应误报: {items:?}");
    assert_eq!(summary["expected_silent_ms"], 0);
    assert_eq!(summary["audio_context"], "idle");
}
