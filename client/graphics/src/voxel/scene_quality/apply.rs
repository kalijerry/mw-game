//! 把要的级别装到正在用的渲染器上。只换变了的资源，区块、贴图、几何贴图和灯影都留着。
use super::super::surface_array::guarded;
use super::super::{shadow, VoxelRenderer};
use super::{Detail, Effects, Scene, ShaderPack};
use crate::caps::Item;
use crate::pipeline::Output;
use crate::Renderer;
use wgpu::Device;

impl VoxelRenderer {
    /// 正在用的四项级别。
    pub fn scene(&self) -> Scene {
        self.pack.scene
    }

    /// 正在用的贴图大小和射线数，已经算上单独改过的项。
    pub(in crate::voxel) fn detail(&self) -> Detail {
        self.pack.scene.detail()
    }

    /// 这一帧真正开着的效果：调用方开的，去掉画质里单独关掉的。
    pub(in crate::voxel) fn shown(&self) -> Effects {
        self.pack.scene.hushed(self.effects)
    }

    /// 换成同一档、级别不同的包。先建好新的再替换，出错时继续用原来的。
    fn set_scene(
        &mut self,
        device: &Device,
        output: Output,
        pack: ShaderPack,
    ) -> Result<(), String> {
        let (old, new) = (self.pack.scene, pack.scene);
        let has_far = pack.caps().far_shadow && new.casts_sun();
        let area = new
            .shadow_map()
            .filter(|area| old.shadow_map() != Some(*area));
        let (built, maps) = guarded(device, || {
            let maps = area.map(|(size, _)| shadow::maps(device, size, has_far));
            (self.layouts.build(device, &pack, output), maps)
        })?;
        self.pipelines = built?;
        self.wide = None;
        self.diagnostic_light = None;
        if let (Some(shadow), Some(maps), Some(area)) = (&mut self.shadow, maps, area) {
            shadow.refit(device, &self.layouts.shadow, maps, (area, has_far));
            // 新的阴影图是空的，下一帧重画。
            self.casters.iter_mut().for_each(|c| c.cache.reset());
        }
        self.pack = pack;
        if new.off(Item::CloudsFog) {
            self.release_clouds(device);
        }
        if old.detail().planar != new.detail().planar {
            self.release_water();
            self.water.failed = false;
        }
        Ok(())
    }
}

impl Renderer {
    /// 按 [`Self::set_quality_request`] 记下的请求装好阴影、云雾、水面和材质细节，
    /// 返回有没有换过。没有变化时什么都不做，有变化时重编管线，画面停一下。
    /// 失败时返回原因，画面继续用原来的。
    pub fn apply_scene_quality(&mut self) -> Result<bool, String> {
        let request = self.quality_request();
        let output = self.stage.base_output(self.stage.mode());
        let Some(v) = &mut self.voxel else {
            return Ok(false);
        };
        let pack = v.pack.fitted(&request);
        if pack.scene == v.pack.scene {
            return Ok(false);
        }
        v.set_scene(&self.screen.device, output, pack)?;
        self.stage.restart();
        Ok(true)
    }

    /// 这一项要的级别是不是已经装上了。
    pub(crate) fn scene_installed(&self, item: Item) -> bool {
        let level = self.voxel.as_ref().and_then(|v| v.scene().level(item));
        level == Some(self.quality_level(item))
    }
}
