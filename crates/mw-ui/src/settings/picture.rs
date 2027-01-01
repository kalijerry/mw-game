//! 画质设置的纯数据：按光影包保存的预设与单项覆盖，全局的镜头偏好。
//! 设备能力、临时回退和禁用原因只在运行时给出，不存盘。
//!
//! 当前包的预设就是 [`Settings::shaders`]，覆盖在 [`Settings::quality`]；
//! 换包时整组寄存到 [`Settings::parked_packs`]，换回来原样取出。

mod analog;
mod camera;
mod cinema;
mod clouds;
mod gi;
mod grade;
mod lens;
mod look;
mod materials;
mod optics_lens;
mod pack;
mod quality;
pub mod sample;
mod sky;
mod water;

pub use analog::{TapeControls, TapePrefs};
pub use camera::{CameraPrefs, ExposureMode, MeterMode, ShutterMode};
pub use cinema::PictureAxis;
pub use clouds::CloudPrefs;
pub use gi::{GiPrefs, Occlusion};
pub use grade::GradePrefs;
pub use lens::{DepthMode, LensItem, LensPrefs, LensStyle, ShownLens};
pub use look::{HdrMode, LookCustomPrefs, LookPrefs, LookPresetId};
pub use materials::MaterialPrefs;
pub use optics_lens::{
    FisheyeCrop, FisheyeKind, LensCoating, OpticalDesign, OpticalLensPrefs, WarpRecon,
};
pub use pack::{ParkedPack, BUILTIN_PACK};
pub use quality::{preset_level, QualityItem, QualityLevel, QualityOverrides};
pub use sky::{SkyDisc, SkyPrefs};

pub use water::{WaterOpticsPrefs, WaterPrefs};

use super::{Settings, ShaderTier};

/// 画面设置的一份拷贝，用于应用前后对照和撤销。
#[derive(Clone, Debug, PartialEq)]
pub struct PictureSnapshot {
    pack: String,
    tier: ShaderTier,
    quality: QualityOverrides,
    global_light: bool,
    glow: bool,
    depth_blur: bool,
    lens: LensPrefs,
    camera: CameraPrefs,
    clouds: CloudPrefs,
    gi: GiPrefs,
    optics: OpticalLensPrefs,
    look: LookPrefs,
    sky: SkyPrefs,
    materials: MaterialPrefs,
    tape: TapePrefs,
    water: WaterPrefs,
}

impl Settings {
    /// 这一项玩家要的级别：有覆盖用覆盖，否则用当前预设。能不能做到由渲染端另报。
    pub fn quality_level(&self, item: QualityItem) -> QualityLevel {
        if let Some(level) = self.quality.get(&item) {
            return *level;
        }
        // 全局光照沿用原有开关。
        if item == QualityItem::IndirectLight && !self.global_light {
            return QualityLevel::Off;
        }
        preset_level(self.shaders, item)
    }

    /// 只改这一项；改回预设值就不再记覆盖。
    pub fn set_quality(&mut self, item: QualityItem, level: QualityLevel) {
        let preset = preset_level(self.shaders, item);
        let mut keep = level != preset;
        if item == QualityItem::IndirectLight && preset != QualityLevel::Off {
            self.global_light = level != QualityLevel::Off;
            keep &= self.global_light;
        }
        if keep {
            self.quality.insert(item, level);
        } else {
            self.quality.remove(&item);
        }
    }

    /// 和当前预设不同的项。为空时按预设名显示，否则显示「自定义」；重新选档前列给玩家看。
    pub fn custom_items(&self) -> Vec<QualityItem> {
        QualityItem::ALL
            .into_iter()
            .filter(|i| self.quality_level(*i) != preset_level(self.shaders, *i))
            .collect()
    }

    /// 选一个整档预设，丢掉单项覆盖。镜头和其他偏好不动。
    pub fn select_preset(&mut self, tier: ShaderTier) {
        self.shaders = tier;
        self.reset_quality(&QualityItem::ALL);
        self.upscale.needs_smoothing = tier.needs_smoothing();
    }

    /// 把这一组项还原成当前预设。
    pub fn reset_quality(&mut self, items: &[QualityItem]) {
        for item in items {
            self.set_quality(*item, preset_level(self.shaders, *item));
        }
    }

    /// 记下现在的画面设置。
    pub fn picture_snapshot(&self) -> PictureSnapshot {
        PictureSnapshot {
            pack: self.shader_pack.clone(),
            tier: self.shaders,
            quality: self.quality.clone(),
            global_light: self.global_light,
            glow: self.glow,
            depth_blur: self.depth_blur,
            lens: self.lens.clone(),
            camera: self.camera.clone(),
            clouds: self.clouds,
            gi: self.gi,
            optics: self.optics.clone(),
            look: self.look.clone(),
            sky: self.sky,
            materials: self.materials,
            tape: self.tape,
            water: self.water,
        }
    }

    /// 撤销到记下时的画面设置。寄存的其他包不受影响。
    pub fn restore_picture(&mut self, saved: &PictureSnapshot) {
        self.select_pack(&saved.pack);
        self.shaders = saved.tier;
        self.quality = saved.quality.clone();
        self.global_light = saved.global_light;
        self.glow = saved.glow;
        self.depth_blur = saved.depth_blur;
        self.lens = saved.lens.clone();
        self.camera = saved.camera.clone();
        self.clouds = saved.clouds;
        self.gi = saved.gi;
        self.optics = saved.optics.clone();
        self.look = saved.look.clone();
        self.sky = saved.sky;
        self.materials = saved.materials;
        self.tape = saved.tape;
        self.water = saved.water;
        self.upscale.needs_smoothing = saved.tier.needs_smoothing();
    }
}
