//! #6276 新增设置项（天际融合雾效、配乐静音间隔、实时音效字幕）的默认、兼容与控件往返测试。

use mw_ui::settings::audio::{DEFAULT_MUSIC_GAP_SECS, MAX_MUSIC_GAP_SECS};
use mw_ui::settings::{Field, Settings};

#[test]
fn improved_fog_music_gap_and_subtitles_round_trip_and_clamp() {
    let mut s = Settings::from_json("{}").unwrap();
    assert!(!s.improved_fog);
    assert!(!s.audio.subtitles);
    assert_eq!(s.audio.music_gap_secs, DEFAULT_MUSIC_GAP_SECS);

    assert!(Settings::is_toggle(Field::ImprovedFog));
    assert!(Settings::is_toggle(Field::Subtitles));
    assert!(!Settings::is_toggle(Field::MusicGap));

    s.toggle(Field::ImprovedFog);
    s.toggle(Field::Subtitles);
    s.set_fraction(Field::MusicGap, 0.5);
    assert!(s.improved_fog);
    assert!(s.audio.subtitles);
    assert_eq!(s.audio.music_gap_secs, 90);
    assert_eq!(s.fraction(Field::ImprovedFog), 1.0);
    assert_eq!(s.fraction(Field::Subtitles), 1.0);
    assert!((s.fraction(Field::MusicGap) - 0.5).abs() < 1e-6);

    let round = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(round, s);

    let clamped = Settings::from_json(r#"{"audio":{"music_gap_secs":9999}}"#).unwrap();
    assert_eq!(clamped.audio.music_gap_secs, MAX_MUSIC_GAP_SECS);

    let text = s.value_text(Field::MusicGap);
    assert!(text.contains("90"), "意外文本: {text}");
}
