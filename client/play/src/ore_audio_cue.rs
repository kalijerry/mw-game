//! 敲击矿石、富矿核心、临近空腔与热液脉的客户端音频事件映射。
//!
//! 本模块仅存在于 `mw-play` 客户端包内，绝不被 `mw-worldgen`、`mw-oredist`、
//! `mw-survey` 或无头服务端引用；静音或资源缺省时安全返回 `None` 降级。

use mw_worldgen::vein_grade::GradeTier;

/// 四类探索勘探听觉提示分层（详见 `docs/design/world/vein-accessibility-av.md`）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OreAudioCue {
    /// 围岩或常规/贫矿敲击闷响。
    HostRockThud = 0,
    /// 富矿晶脉清脆共鸣。
    RichVeinChime = 1,
    /// 临近未揭露空腔的低沉回声。
    NearbyCavityEcho = 2,
    /// 热液脉/喷口邻域轻蒸汽嘶鸣。
    HydrothermalHiss = 3,
}

impl OreAudioCue {
    /// 全部四类勘探音效提示。
    pub const ALL: [Self; 4] = [
        Self::HostRockThud,
        Self::RichVeinChime,
        Self::NearbyCavityEcho,
        Self::HydrothermalHiss,
    ];

    /// 返回稳定音效资源键名。
    pub const fn event_key(self) -> &'static str {
        match self {
            Self::HostRockThud => "ore.cue.host_rock_thud",
            Self::RichVeinChime => "ore.cue.rich_vein_chime",
            Self::NearbyCavityEcho => "ore.cue.cavity_echo",
            Self::HydrothermalHiss => "ore.cue.hydrothermal_hiss",
        }
    }

    /// 返回提示优先级（数值越大越优先播放）。
    pub const fn priority(self) -> u8 {
        match self {
            Self::HostRockThud => 1,
            Self::RichVeinChime => 2,
            Self::NearbyCavityEcho => 3,
            Self::HydrothermalHiss => 4,
        }
    }

    /// 返回建议最小触发冷却间隔（毫秒），防止连续敲击刷屏。
    pub const fn cooldown_ms(self) -> u32 {
        match self {
            Self::HostRockThud => 150,
            Self::RichVeinChime => 250,
            Self::NearbyCavityEcho => 400,
            Self::HydrothermalHiss => 1200,
        }
    }
}

/// 根据品位壳层与周围环境选择音效提示；静音时安全返回 `None`。
pub const fn select_ore_audio_cue(
    tier: GradeTier,
    near_cavity: bool,
    near_thermal: bool,
    muted: bool,
) -> Option<OreAudioCue> {
    if muted {
        return None;
    }
    if near_thermal {
        Some(OreAudioCue::HydrothermalHiss)
    } else if near_cavity {
        Some(OreAudioCue::NearbyCavityEcho)
    } else if matches!(tier, GradeTier::Rich) {
        Some(OreAudioCue::RichVeinChime)
    } else {
        Some(OreAudioCue::HostRockThud)
    }
}

/// 解析客户端实际可播放的音效键；静音或音频资源不可用时安全降级为 `None`。
pub fn resolve_ore_audio_key(
    tier: GradeTier,
    near_cavity: bool,
    near_thermal: bool,
    muted: bool,
    asset_ready: impl FnOnce(&str) -> bool,
) -> Option<&'static str> {
    let cue = select_ore_audio_cue(tier, near_cavity, near_thermal, muted)?;
    let key = cue.event_key();
    asset_ready(key).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cue_priority_and_mute_fallback_match_spec() {
        assert_eq!(
            select_ore_audio_cue(GradeTier::Rich, true, true, false),
            Some(OreAudioCue::HydrothermalHiss)
        );
        assert_eq!(
            select_ore_audio_cue(GradeTier::Rich, true, false, false),
            Some(OreAudioCue::NearbyCavityEcho)
        );
        assert_eq!(
            select_ore_audio_cue(GradeTier::Rich, false, false, false),
            Some(OreAudioCue::RichVeinChime)
        );
        assert_eq!(
            select_ore_audio_cue(GradeTier::Standard, false, false, false),
            Some(OreAudioCue::HostRockThud)
        );
        assert_eq!(
            select_ore_audio_cue(GradeTier::Rich, true, true, true),
            None
        );
        assert_eq!(
            resolve_ore_audio_key(GradeTier::Rich, false, false, false, |_| false),
            None
        );
        assert_eq!(
            resolve_ore_audio_key(GradeTier::Rich, false, false, false, |_| true),
            Some("ore.cue.rich_vein_chime")
        );
    }
}
