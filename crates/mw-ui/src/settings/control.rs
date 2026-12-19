//! 设置项与滑块/开关控件之间的映射。

use super::audio::SoundChannel;
use super::{Field, Settings, FPS_CAPS};

fn audio_channel(f: Field) -> Option<SoundChannel> {
    match f {
        Field::AudioMusic => Some(SoundChannel::Music),
        Field::AudioAmbient => Some(SoundChannel::Ambient),
        Field::AudioBlocks => Some(SoundChannel::Blocks),
        Field::AudioMovement => Some(SoundChannel::Movement),
        Field::AudioCreatures => Some(SoundChannel::Creatures),
        Field::AudioUi => Some(SoundChannel::Ui),
        _ => None,
    }
}

impl Settings {
    /// 该设置项是否为布尔开关。
    pub fn is_toggle(f: Field) -> bool {
        matches!(
            f,
            Field::Vsync
                | Field::ShowFps
                | Field::LookPanel
                | Field::AdvancedTips
                | Field::DevProbe
                | Field::MuteUnfocused
        )
    }

    /// 翻转布尔开关设置项。
    pub fn toggle(&mut self, f: Field) {
        match f {
            Field::Vsync => self.vsync = !self.vsync,
            Field::ShowFps => self.show_fps = !self.show_fps,
            Field::LookPanel => self.look_panel = !self.look_panel,
            Field::AdvancedTips => self.advanced_tips = !self.advanced_tips,
            Field::DevProbe => self.dev_probe = !self.dev_probe,
            Field::MuteUnfocused => self.audio.mute_unfocused = !self.audio.mute_unfocused,
            _ => {}
        }
    }

    /// 滑块位置，0 至 1。开关返回 0 或 1。
    pub fn fraction(&self, f: Field) -> f32 {
        if let Some(ch) = audio_channel(f) {
            return self.audio.channel_volume(ch);
        }
        match f {
            Field::RenderDistance => (self.render_distance as f32 - 2.0) / 30.0,
            Field::DetailDistance => (self.detail_distance as f32 - 2.0) / 30.0,
            Field::Fov => (self.fov - 50.0) / 60.0,
            Field::Sensitivity => (self.sensitivity - 0.1) / 2.9,
            Field::GuiScale => self.gui_scale.round().clamp(0.0, 3.0) / 3.0,
            Field::Volume => self.master_volume,
            Field::MuteUnfocused => self.audio.mute_unfocused as u8 as f32,
            Field::Vsync => self.vsync as u8 as f32,
            Field::FpsCap => {
                let i = FPS_CAPS
                    .iter()
                    .position(|c| *c == self.fps_cap)
                    .unwrap_or(FPS_CAPS.len() - 1);
                i as f32 / (FPS_CAPS.len() - 1) as f32
            }
            Field::ShowFps => self.show_fps as u8 as f32,
            Field::LookPanel => self.look_panel as u8 as f32,
            Field::AdvancedTips => self.advanced_tips as u8 as f32,
            Field::DevProbe => self.dev_probe as u8 as f32,
            Field::AudioMusic
            | Field::AudioAmbient
            | Field::AudioBlocks
            | Field::AudioMovement
            | Field::AudioCreatures
            | Field::AudioUi => unreachable!("handled above"),
        }
    }

    /// 按 0..=1 的滑块比例写入设置值（按步长取整）。
    pub fn set_fraction(&mut self, f: Field, t: f32) {
        let t = t.clamp(0.0, 1.0);
        if let Some(ch) = audio_channel(f) {
            self.audio.set_channel_volume(ch, (t * 20.0).round() / 20.0);
            return;
        }
        match f {
            Field::RenderDistance => self.render_distance = (2.0 + t * 30.0).round() as u32,
            Field::DetailDistance => self.detail_distance = (2.0 + t * 30.0).round() as u32,
            Field::Fov => self.fov = (50.0 + t * 60.0).round(),
            Field::Sensitivity => self.sensitivity = ((0.1 + t * 2.9) * 20.0).round() / 20.0,
            // 四档：自动、1×、2×、3×。
            Field::GuiScale => self.gui_scale = (t * 3.0).round(),
            Field::Volume => self.master_volume = (t * 20.0).round() / 20.0,
            Field::FpsCap => {
                let i = (t * (FPS_CAPS.len() - 1) as f32).round() as usize;
                self.fps_cap = FPS_CAPS[i];
            }
            Field::Vsync
            | Field::ShowFps
            | Field::LookPanel
            | Field::AdvancedTips
            | Field::DevProbe
            | Field::MuteUnfocused => {}
            Field::AudioMusic
            | Field::AudioAmbient
            | Field::AudioBlocks
            | Field::AudioMovement
            | Field::AudioCreatures
            | Field::AudioUi => unreachable!("handled above"),
        }
    }

    /// 面向玩家展示的当前值文本。
    pub fn value_text(&self, f: Field) -> String {
        if let Some(ch) = audio_channel(f) {
            return format!("{}%", (self.audio.channel_volume(ch) * 100.0).round());
        }
        match f {
            Field::RenderDistance => format!("{} 区块", self.render_distance),
            Field::DetailDistance => format!("{} 区块", self.detail_distance),
            Field::Fov => format!("{}°", self.fov),
            Field::Sensitivity => format!("{:.2}", self.sensitivity),
            Field::GuiScale if self.gui_scale <= 0.0 => "自动".into(),
            Field::GuiScale => format!("{}×", self.gui_scale),
            Field::Volume => format!("{}%", (self.master_volume * 100.0).round()),
            Field::MuteUnfocused => if self.audio.mute_unfocused {
                "开"
            } else {
                "关"
            }
            .into(),
            Field::FpsCap => match self.fps_cap {
                0 => "不限".into(),
                n => format!("{n}"),
            },
            Field::Vsync => if self.vsync { "开" } else { "关" }.into(),
            Field::ShowFps => if self.show_fps { "开" } else { "关" }.into(),
            Field::LookPanel => if self.look_panel { "开" } else { "关" }.into(),
            Field::AdvancedTips => if self.advanced_tips { "开" } else { "关" }.into(),
            Field::DevProbe => if self.dev_probe { "开" } else { "关" }.into(),
            Field::AudioMusic
            | Field::AudioAmbient
            | Field::AudioBlocks
            | Field::AudioMovement
            | Field::AudioCreatures
            | Field::AudioUi => unreachable!("handled above"),
        }
    }
}
