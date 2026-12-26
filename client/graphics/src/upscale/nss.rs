//! 外置神经采样实验。桌面端显式选择后才加载，模型与运行库不进仓库。
use super::{Inputs, Upscaler};
use native::Context;
use passes::Passes;
use std::sync::Arc;
use tensor::Tensor;
use wgpu::*;
mod device;
mod native;
mod passes;
mod tensor;
pub(super) use device::open;
pub(super) use native::Library;

struct Frame {
    // 先等原生提交结束并释放上下文，之后再释放它记录过的张量。
    context: Context,
    input: Tensor,
    kpn: Tensor,
    temporal: [Tensor; 2],
    aux: [Buffer; 2],
    history: [TextureView; 2],
    render: [u32; 2],
    display: [u32; 2],
    slot: usize,
    valid: bool,
}

fn grid(
    mid: bool,
    render: [u32; 2],
    display: [u32; 2],
    limit: u64,
) -> Result<([u32; 2], u64), String> {
    if render.iter().zip(display).any(|(&r, d)| {
        !(if mid { 16..=8192 } else { 8..=4096 }).contains(&r) || r > d || d > r * 2 + 1
    }) {
        return Err("神经采样需要 50% 至 100% 的有效输入尺寸".into());
    }
    let [w, h] = render.map(|v| (if mid { v / 2 } else { v }).next_multiple_of(8));
    let pixels = u64::from(w) * u64::from(h);
    if pixels > 4096 * 2304 || pixels * 16 > limit {
        return Err("神经采样张量超出设备或运行库限制".into());
    }
    Ok(([w, h], pixels))
}

impl Frame {
    fn new(
        device: &Device,
        queue: &Queue,
        library: Arc<Library>,
        render: [u32; 2],
        display: [u32; 2],
    ) -> Result<Self, String> {
        let caps = device.limits();
        let mid = library.mid;
        let (size, n) = grid(
            mid,
            render,
            display,
            caps.max_buffer_size
                .min(caps.max_storage_buffer_binding_size.into()),
        )?;
        let context = Context::new(device, library, size)?;
        let tensor = |bytes| Tensor::new(device, queue, bytes);
        let input = tensor(n * 12)?;
        let kpn = tensor(if mid { n } else { n / 16 * 36 })?;
        let temporal = [tensor(n * 4)?, tensor(n * 4)?];
        let aux = std::array::from_fn(|_| {
            device.create_buffer(&BufferDescriptor {
                label: Some("sampling motion"),
                size: n * 16,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        });
        let history = std::array::from_fn(|_| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some("sampling history"),
                    size: Extent3d {
                        width: display[0],
                        height: display[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba16Float,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        });
        Ok(Self {
            context,
            input,
            kpn,
            temporal,
            aux,
            history,
            render,
            display,
            slot: 0,
            valid: false,
        })
    }
}

pub(super) struct Nss {
    device: Device,
    library: Arc<Library>,
    passes: Passes,
    frame: Result<Frame, String>,
    queue: Option<Queue>,
    tail: Option<BindGroup>,
}

impl Nss {
    pub fn new(device: &Device, library: Arc<Library>, linear: bool) -> Result<Self, String> {
        let passes = crate::guarded(device, || Passes::new(device, linear, library.mid))?;
        Ok(Self {
            device: device.clone(),
            library,
            passes,
            frame: Err("神经采样尚未设置尺寸".into()),
            queue: None,
            tail: None,
        })
    }
}

impl Upscaler for Nss {
    fn release(&mut self, _: &Queue) {
        self.tail = None;
        self.frame = Err("神经采样正在调整尺寸".into());
    }

    fn resize(&mut self, queue: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.release(queue);
        self.queue = Some(queue.clone());
        self.frame = crate::guarded(&self.device, || {
            Frame::new(&self.device, queue, self.library.clone(), render, display)
        })
        .and_then(|v| v);
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let frame = self.frame.as_ref().map_err(Clone::clone)?;
        let queue = self.queue.as_ref().ok_or("神经采样尚未准备好")?;
        let [pre, post] = crate::guarded(&self.device, || {
            self.passes.bind(&self.device, queue, frame, i)
        })?;
        // 先独立录好推理，再动场景编码器，失败时可完整回退。
        let own = frame.context.record(
            frame.input.slice,
            frame.kpn.slice,
            frame.temporal[1 - frame.slot].slice,
        )?;
        self.passes.prepare(encoder, &pre, frame.render);
        self.tail = Some(post);
        Ok(Some(own))
    }

    fn after_native(&mut self, encoder: &mut CommandEncoder) {
        if let (Ok(f), Some(post)) = (&mut self.frame, self.tail.take()) {
            self.passes.reconstruct(encoder, &post, f.display);
            f.slot = 1 - f.slot;
            f.valid = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::grid;
    #[test]
    fn padded_grid_respects_limits() {
        assert_eq!(
            grid(false, [1715, 965], [2560, 1440], u64::MAX).unwrap().0,
            [1720, 968]
        );
        assert_eq!(
            grid(true, [1715, 965], [2560, 1440], u64::MAX).unwrap().0,
            [864, 488]
        );
        assert!(grid(false, [1280, 720], [2560, 1440], 1280 * 720 * 16 - 1).is_err());
        assert!(grid(false, [4096; 2], [4096; 2], u64::MAX).is_err());
        assert!(grid(false, [u32::MAX, 1], [1; 2], u64::MAX).is_err());
    }
}
