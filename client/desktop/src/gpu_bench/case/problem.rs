//! 从 `case` 拆出：`problem`、`apply`。

use super::*;

impl Case {
    pub fn problem(&self, gpu: &Renderer) -> Option<String> {
        let (size, failed) = gpu.render_size();
        if size != self.render_size() {
            return Some(format!("实际绘制尺寸不符：{}×{}", size[0], size[1]));
        }
        if gpu.external_upscaling() {
            return Some("已被实验超分替换".into());
        }
        if let Some(what) = self.mismatch(gpu.upscale_method()) {
            let why = failed.or_else(|| gpu.upscale_refused());
            return Some(why.map_or_else(|| what.to_owned(), |e| format!("{what}（{e}）")));
        }
        self.missing_effect(gpu.gpu_passes()).map(str::to_owned)
    }

    /// 从 `now` 切到这份配置，只改不同的部分。返回渲染器用不了时的说明。
    pub fn apply(&self, gpu: &mut Renderer, now: Option<&Case>) -> Result<(), String> {
        let fast = crate::fast_raster::enabled();
        let msaa = |c: &Case| !fast && c.off != Some(Toggle::Msaa);
        if now.is_none_or(|n| n.tier != self.tier) {
            view::set_shaders(gpu, self.tier)?;
        }
        if now.is_none_or(|n| n.glow != self.glow) {
            gpu.set_glow(self.glow)?;
        }
        if now.is_none_or(|n| msaa(n) != msaa(self)) {
            gpu.set_multisample(msaa(self))?;
        }
        if now.is_none_or(|n| n.size != self.size) {
            gpu.resize(self.size);
            gpu.keep_offscreen_target();
        }
        crate::render_host::set_occlusion(gpu, self.cull)?;
        gpu.set_quality(self.quality());
        if fast && gpu.samples() != 1 {
            return Err("快速光栅未使用单采样".into());
        }
        let (voxels, _) = gpu.voxels().ok_or("体素渲染器未启用")?;
        if voxels.tier() != self.tier {
            return Err("实际光影档位与请求不符".into());
        }
        if voxels.fast_raster() != fast {
            return Err("快速光栅的实际开关与请求不符".into());
        }
        voxels.effects = self.off.map_or(Effects::ALL, Toggle::effects);
        Ok(())
    }
}
