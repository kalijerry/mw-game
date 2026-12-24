//! 把真正的着色器放进计算管线跑，读回每个顶点。
use super::super::*;
use crate::voxel::pack;
use crate::Renderer;
use wgpu::util::{BufferInitDescriptor, DeviceExt};

/// 接在真正的着色器后面：照顶点缓冲的布局拆开，算完写回来。
const PROBE: &str = "
@group(0) @binding(0) var<storage, read> probe_v: array<u32>;
@group(0) @binding(1) var<storage, read> probe_j: array<u32>;
@group(0) @binding(2) var<storage, read> probe_m: array<u32>;
@group(0) @binding(3) var<storage, read_write> probe_out: array<vec4<u32>>;
fn probe_f(k: u32) -> vec4<f32> {
    return bitcast<vec4<f32>>(vec4(probe_m[k], probe_m[k + 1u], probe_m[k + 2u], probe_m[k + 3u]));
}
@compute @workgroup_size(64) fn probe(@builtin(global_invocation_id) id: vec3<u32>) {
    let count = arrayLength(&probe_v) / 5u;
    if id.x >= count { return; }
    let v = id.x * 5u;
    let j = id.x * 4u;
    let m = id.y * 20u;
    let i = In(bitcast<vec3<f32>>(vec3(probe_v[v], probe_v[v + 1u], probe_v[v + 2u])),
        unpack4xU8(probe_v[v + 3u]), unpack4xU8(probe_v[v + 4u]));
    let joint = Joint(bitcast<vec3<f32>>(vec3(probe_j[j], probe_j[j + 1u], probe_j[j + 2u])),
        unpack4xI8(probe_j[j + 3u]));
    let one = Creature(probe_f(m), probe_f(m + 4u), probe_f(m + 8u), probe_f(m + 12u),
        probe_f(m + 16u).xyz, unpack4xU8(probe_m[m + 19u]));
    let o = creature_worn(i, joint, one);
    let at = (id.y * count + id.x) * 2u;
    probe_out[at] = vec4(bitcast<vec3<u32>>(creature_at(i, joint, one)), pack4xU8(o.a));
    probe_out[at + 1u] = vec4(pack4xU8(o.l), 0u, 0u, 0u);
}
";

pub fn pipeline(r: &Renderer) -> ComputePipeline {
    let device = &r.screen.device;
    // 只留用得到的那一组：原来的第 0 组和这里撞号，换到别处。
    let source = pack::BUILTIN.replace("@group(0)", "@group(3)") + PROBE;
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(source.into()),
    });
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("probe"),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// 显卡算出的顶点，逐只排开。
pub fn on_gpu(
    r: &Renderer,
    pipeline: &ComputePipeline,
    inputs: [&[u8]; 3],
    count: usize,
) -> Vec<u32> {
    let (device, queue) = (&r.screen.device, &r.screen.queue);
    let mut buffers = inputs.map(|contents| {
        device.create_buffer_init(&BufferInitDescriptor {
            label: None,
            contents,
            usage: BufferUsages::STORAGE,
        })
    });
    let size = (count * 32) as u64;
    let made = |usage| {
        device.create_buffer(&BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let out = made(BufferUsages::STORAGE | BufferUsages::COPY_SRC);
    let read = made(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
    let entries: Vec<_> = buffers
        .iter_mut()
        .map(|b| &*b)
        .chain([&out])
        .enumerate()
        .map(|(i, b)| BindGroupEntry {
            binding: i as u32,
            resource: b.as_entire_binding(),
        })
        .collect();
    let group = device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    let each = inputs[0].len() / 20;
    pass.dispatch_workgroups(each.div_ceil(64) as u32, (count / each) as u32, 1);
    drop(pass);
    encoder.copy_buffer_to_buffer(&out, 0, &read, 0, size);
    queue.submit([encoder.finish()]);
    read.slice(..)
        .map_async(MapMode::Read, |r| r.expect("读回"));
    device.poll(PollType::wait_indefinitely()).expect("等显卡");
    let words = bytemuck::cast_slice(&read.slice(..).get_mapped_range()).to_vec();
    words
}
