//! 镜头通道的注册位置。三个位置各装各的，没装就跳过。
use super::{lens_report, LensGpu, LensInputs, LensReport, LensSettings};
use crate::caps::{Channels, Reason};
use crate::Renderer;
use wgpu::{Device, TextureView};

/// 能装镜头通道的位置，按运行顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// 算日月各露出几成。
    Visibility,
    /// 找出场景里的亮点。
    Highlights,
    /// 用前两步的结果画出要叠加的光。
    Optics,
}

impl Slot {
    /// 全部，按运行顺序。
    pub const ALL: [Self; 3] = [Self::Visibility, Self::Highlights, Self::Optics];
}

/// 装在某个位置上的通道。
pub trait LensPass {
    /// 要用哪些通道，缺了就不会调用 [`Self::record`]。
    fn needs(&self) -> Channels;

    /// 录这一帧的命令，返回结果贴图；这一帧没东西可画时返回 `None`。
    /// 只能读输入，不能改场景颜色。
    fn record(&mut self, gpu: &mut LensGpu<'_>, inputs: &LensInputs<'_>) -> Option<TextureView>;
}

/// 跑完三个位置的结果。
#[derive(Default)]
pub struct LensOutput {
    /// 要叠加到场景上的线性光，在色调映射之前加。`None` 是没有。
    pub light: Option<TextureView>,
    /// 各位置没跑的原因，顺序同 [`Slot::ALL`]。跑了的和不需要跑的都是 `None`。
    pub skipped: [Option<Reason>; 3],
}

/// 镜头设置，和装上的通道。
#[derive(Default)]
pub struct LensRack {
    /// 现在的设置。
    pub settings: LensSettings,
    pub(crate) tape: crate::post::analog::Tape,
    pub(crate) cube_lut: Option<crate::post::look::CubeLut>,
    pub(crate) lut_revision: u64,
    passes: [Option<Box<dyn LensPass>>; 3],
    /// 自带的高级镜头在这块显卡上建不出来。
    failed: bool,
}

impl LensRack {
    /// 装上一个通道，原来的换掉。
    pub fn install(&mut self, slot: Slot, pass: Box<dyn LensPass>) {
        self.passes[slot as usize] = Some(pass);
    }

    /// 撤掉一个位置上的通道。
    pub fn remove(&mut self, slot: Slot) {
        self.passes[slot as usize] = None;
    }

    /// 这个位置装了没有。
    pub fn has(&self, slot: Slot) -> bool {
        self.passes[slot as usize].is_some()
    }

    /// 这个位置现在能不能跑，不能时给原因。
    pub fn ready(&self, slot: Slot, have: Channels) -> Result<(), Reason> {
        let pass = self.passes[slot as usize].as_ref();
        let needs = pass.ok_or(Reason::NotInstalled)?.needs();
        have.lacks(needs).map_or(Ok(()), |c| Err(Reason::Pack(c)))
    }

    /// 依次跑三个位置，后面的能读到前面的结果。每帧由合成的一方调用一次，在测光之后。
    /// 高级镜头全关着时什么也不做。
    pub fn run(&mut self, gpu: &mut LensGpu<'_>, mut inputs: LensInputs<'_>) -> LensOutput {
        let mut out = LensOutput::default();
        if !inputs.settings.optics.any() {
            return out;
        }
        let have = inputs.channels();
        for slot in Slot::ALL {
            if let Err(why) = self.ready(slot, have) {
                out.skipped[slot as usize] = Some(why);
                continue;
            }
            let pass = self.passes[slot as usize].as_mut();
            let made = pass.and_then(|p| p.record(gpu, &inputs));
            match slot {
                Slot::Visibility => inputs.visibility = made,
                Slot::Highlights => inputs.highlights = made,
                Slot::Optics => out.light = made,
            }
        }
        out
    }
}

impl Renderer {
    /// 换镜头设置。不动画质、视角和光影包。
    /// 第一次打开高级镜头时才建它的通道；建不出来就把那一组关掉。
    pub fn set_lens_settings(&mut self, mut settings: LensSettings) {
        if settings.optics.any() && !self.lens.has(Slot::Optics) {
            if !self.lens.failed {
                if let Err(e) = crate::optics::install(self) {
                    eprintln!("高级镜头不可用，已关闭：{e}");
                    self.lens.failed = true;
                }
            }
            if self.lens.failed {
                settings.optics = Default::default();
            }
        }
        if let Some(v) = self.voxel.as_mut() {
            v.set_polarizer(settings.basic.camera.cpl_uniform());
        }
        self.lens.settings = settings;
    }

    /// 现在的镜头设置。
    pub fn lens_settings(&self) -> LensSettings {
        self.lens.settings
    }

    /// 设置 3D `.cube` LUT（`None` 恢复单位表）。不影响画质档位，并跨管线重建保留。
    pub fn set_cube_lut(&mut self, lut: Option<crate::post::look::CubeLut>) {
        self.lens.cube_lut = lut;
        self.lens.lut_revision = self.lens.lut_revision.wrapping_add(1);
        if let Some(post) = self.stage.post.as_mut() {
            post.sync_cube_lut(self.lens.lut_revision, self.lens.cube_lut.as_ref());
        }
    }

    /// 解析并应用 `.cube` 文本；非法时自动回退单位表并返回具体错误。
    pub fn load_cube_lut_from_str(
        &mut self,
        text: &str,
    ) -> Result<(), crate::post::look::CubeLutError> {
        match crate::post::look::cube::parse_cube_lut(text) {
            Ok(lut) => {
                self.set_cube_lut(Some(lut));
                Ok(())
            }
            Err(err) => {
                self.set_cube_lut(None);
                Err(err)
            }
        }
    }

    /// 在一个位置装上镜头通道。创建时显卡报错就返回原因，那个位置保持原样。
    pub fn set_lens_pass(
        &mut self,
        slot: Slot,
        make: impl FnOnce(&Device) -> Box<dyn LensPass>,
    ) -> Result<(), String> {
        let device = &self.screen.device;
        let pass = crate::guarded(device, || make(device))?;
        self.lens.install(slot, pass);
        Ok(())
    }

    /// 撤掉一个位置上的镜头通道。
    pub fn remove_lens_pass(&mut self, slot: Slot) {
        self.lens.remove(slot);
    }

    /// 镜头各项的情况。自带的通道还没建也算装上了，打开时才建。
    pub fn lens_report(&self) -> Vec<LensReport> {
        let (pack, device) = (self.pack_supply().channels, self.device_supply().channels);
        lens_report(&self.lens.settings, pack, device, |slot| {
            self.lens.has(slot) || !self.lens.failed
        })
    }
}
