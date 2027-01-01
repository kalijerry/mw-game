//! 从 `backend/draw.rs` 拆出的状态查询、归档保存、插帧回读与目标重建逻辑。

use super::*;
use objc2_metal::MTLDevice;

impl Backend {
    pub(crate) fn report(&self) -> &MetalReport {
        &self.device.report
    }

    pub(crate) fn wait_idle(&self) {
        self.shots.wait_pending();
        self.device.wait_idle();
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        self.surface.size()
    }

    pub(crate) fn render_size(&self) -> [u32; 2] {
        self.targets.render_size
    }

    pub(crate) fn upscale_mode(&self) -> UpscaleMode {
        self.upscale_mode
    }

    pub(crate) fn upscale_active_mode(&self) -> UpscaleMode {
        self.metalfx.active_mode()
    }

    pub(crate) fn upscale_refused(&self) -> Option<&str> {
        self.metalfx.upscale_error()
    }

    pub(crate) fn frame_interpolation(&self) -> bool {
        self.frame_interpolation
    }

    pub(crate) fn frame_generation_problem(&self) -> Option<&str> {
        self.framegen.problem()
    }

    pub(crate) fn generation_state(&self) -> Option<crate::tier::GenerationState> {
        self.framegen.state()
    }

    pub(crate) fn presented(&self) -> Option<crate::tier::PresentedCounts> {
        self.framegen.presented()
    }

    pub(crate) fn presented_gaps(&self) -> Option<[f32; 2]> {
        self.framegen.gaps_ms()
    }

    pub(crate) fn clear_scene_meshes(&mut self) {
        self.world_voxels.clear_meshes();
        self.attached.clear_spaces();
    }

    pub(crate) fn has_scene_mesh(&self, key: [i64; 3]) -> bool {
        self.world_voxels.has_mesh(key)
    }

    pub(crate) fn chunk_count(&self) -> usize {
        self.voxels.chunk_count()
    }

    pub(crate) fn allocated_bytes(&self) -> Option<u64> {
        Some(self.device.raw.currentAllocatedSize() as u64)
    }

    pub(crate) fn save_pipeline_archive(&self, path: &Path) -> Result<(), String> {
        self.device.save_binary_archive(path)
    }

    pub(crate) fn read_interpolated_rgba(&self) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
        if !self.last_interpolated {
            return Ok(None);
        }
        self.device.wait_idle();
        let data = readback_rgba(
            &self.device.raw,
            &self.device.queue,
            &self.targets.interp_output,
        )?;
        Ok(Some(data))
    }

    pub(super) fn rebuild_targets_and_fx(&mut self) -> Result<(), String> {
        let output_size = self.surface.size();
        let render_size = compute_render_size(output_size, self.render_scale, self.upscale_mode);
        if self.targets.render_size != render_size || self.targets.output_size != output_size {
            match Targets::new(&self.device.raw, render_size, output_size) {
                Ok(targets) => {
                    self.targets = targets;
                    self.history.reset();
                }
                Err(err) => {
                    if self.frame_interpolation {
                        self.frame_interpolation = false;
                        self.last_interpolated = false;
                        self.framegen.set_problem(err.clone());
                    }
                    return Err(err);
                }
            }
        }
        if let Err(err) = self.metalfx.configure(
            &self.device.raw,
            render_size,
            output_size,
            self.upscale_mode,
            self.frame_interpolation,
        ) {
            self.frame_interpolation = false;
            self.last_interpolated = false;
            self.framegen.set_problem(err.clone());
            return Err(err);
        }
        Ok(())
    }
}
