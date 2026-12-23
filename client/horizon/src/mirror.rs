//! 水中倒影里的远景：换上翻到水面底下的相机，用同一条管线再画一遍。
use crate::pipeline::Uniforms;
use crate::{Horizon, Target};
use mw_graphics::effect::MirrorView;
use wgpu::*;

/// 各张倒影的全局量缓冲和本帧的绑定组，按倒影编号排。
#[derive(Default)]
pub(crate) struct Mirrors {
    each: Vec<(Buffer, Option<BindGroup>)>,
}

impl Mirrors {
    pub(crate) fn group(&self, index: usize) -> Option<&BindGroup> {
        self.each.get(index)?.1.as_ref()
    }
}

/// 换上倒影的相机，光照和地形不变。
fn seen_from(now: &Uniforms, view: &MirrorView) -> Uniforms {
    let mut out = *now;
    out.inv_eye_proj = view.eye_proj.inverse().to_cols_array_2d();
    out.eye_proj = view.eye_proj.to_cols_array_2d();
    out.eye = view.eye.extend(now.eye[3]).to_array();
    out.sky_up[3] = view.size[0] as f32;
    out.sky_side[3] = view.size[1] as f32;
    out.main_light[3] = view.surface;
    out
}

impl Horizon {
    /// 备好这几张倒影。主画面这一帧没有远景时也没有倒影。
    pub(crate) fn mirror_all(
        &mut self,
        device: &Device,
        queue: &Queue,
        views: &[MirrorView],
    ) -> bool {
        self.mirrors.each.iter_mut().for_each(|m| m.1 = None);
        let Some(p) = self.pipeline.as_ref().filter(|_| self.ready.is_some()) else {
            return false;
        };
        for view in views {
            while self.mirrors.each.len() <= view.index {
                let buffer = device.create_buffer(&BufferDescriptor {
                    label: Some("horizon mirrored"),
                    size: std::mem::size_of::<Uniforms>() as u64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.mirrors.each.push((buffer, None));
            }
            let buffer = &self.mirrors.each[view.index].0;
            let uniforms = seen_from(&self.now, view);
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(&uniforms));
            let group = self.group(device, p, buffer, Target::Scene);
            self.mirrors.each[view.index].1 = Some(group);
        }
        !views.is_empty()
    }
}
