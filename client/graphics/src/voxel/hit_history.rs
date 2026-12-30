//! 主相机体素反射命中试验。每四个 8×8 像素块存一块，槽位归该片元独占。
use super::{clear, deferred, pack::ShaderPack};
use crate::pipeline::Output;
use std::{borrow::Cow, sync::OnceLock};
use wgpu::*;

pub(super) const BINDING: u32 = 18;
const HEADER: u64 = 20;
const CANDIDATE: u64 = 28;

fn flag(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v == "1")
}

pub(super) fn enabled(device: &Device) -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| flag("MW_HIT_REUSE"))
        && device.limits().max_storage_buffers_per_shader_stage >= 5
}

pub(super) fn source(source: &str, enabled: bool) -> Cow<'_, str> {
    if enabled {
        return Cow::Borrowed(source);
    }
    source
        .replace(
            include_str!("shaders/top/hit_history.wgsl"),
            "const HIT_REUSE = false;\n\
             fn hit_receiver(to: vec3<f32>, shape: vec2<f32>, mat: vec4<f32>, shown: vec4<f32>) {}\n\
             fn hit_plan(s: Skin, face: vec3<f32>, v: vec3<f32>, phase: f32) -> HitPlan { return NO_HIT_PLAN; }\n\
             fn hit_read(slot: u32, start: vec3<f32>, wide: f32) -> HitReplay { return NO_HIT_REPLAY; }\n\
             fn hit_record(slot: u32, layer: f32, met: Met, start: vec3<f32>, there: f32) {}\n",
        )
        .into()
}

pub(super) fn pipeline(
    device: &Device,
    pack: &ShaderPack,
    layout: &PipelineLayout,
    output: Output,
) -> RenderPipeline {
    let source = clear::pipelines::source(device, &pack.source, true);
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("reflection hit reuse"),
        source: ShaderSource::Wgsl(source.into()),
    });
    deferred::light_pipeline(device, &module, layout, output)
}

pub(super) fn entry() -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding: BINDING,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn bytes([width, height]: [u32; 2]) -> u64 {
    HEADER + CANDIDATE * 64 * u64::from(width.div_ceil(16)) * u64::from(height.div_ceil(16))
}

pub(super) fn buffer(device: &Device, size: [u32; 2]) -> Option<Buffer> {
    let size = bytes(size);
    let limits = device.limits();
    if size > limits.max_buffer_size || size > limits.max_storage_buffer_binding_size {
        return None;
    }
    Some(device.create_buffer(&BufferDescriptor {
        label: Some("reflection hit history"),
        size,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    }))
}

pub(super) fn begin(queue: &Queue, buffer: &Buffer, stamp: u32) -> bool {
    static COUNT: OnceLock<bool> = OnceLock::new();
    // 与八帧轮换错开，避免探针始终只采到两个相位。
    let count = stamp != 0 && stamp % 17 < 2 && *COUNT.get_or_init(|| flag("MW_HIT_REUSE_COUNT"));
    let header = [stamp, u32::from(count), 0, 0, 0];
    queue.write_buffer(buffer, 0, bytemuck::cast_slice(&header));
    count
}

pub(super) fn count(device: &Device, encoder: &mut CommandEncoder, buffer: &Buffer, stamp: u32) {
    let output = device.create_buffer(&BufferDescriptor {
        label: Some("reflection hit counters"),
        size: 12,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(buffer, 8, &output, 0, 12);
    let mapped = output.clone();
    encoder.map_buffer_on_submit(&output, MapMode::Read, .., move |result| {
        if result.is_ok() {
            let slice = mapped.slice(..).get_mapped_range();
            let counts: &[u32] = bytemuck::cast_slice(&slice);
            eprintln!(
                "reflection hit reuse frame {stamp}: sampled eligible {}, accepted {}, accepted on full-sampling frames {} (1/16 of cache pixels)",
                counts[0], counts[1], counts[2]
            );
            drop(slice);
            mapped.unmap();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_storage_includes_partial_edge_groups() {
        assert_eq!(bytes([1, 1]), HEADER + 64 * CANDIDATE);
        assert_eq!(bytes([17, 19]), HEADER + 256 * CANDIDATE);
        assert_eq!(bytes([1664, 890]), 10_436_628);
    }
}
