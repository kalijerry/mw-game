//! 离屏执行三级合并。参考值直接逐个读取子方向，不依赖着色器的压缩布局。
use super::{Buffers, Pipelines};
use crate::buffers::BINS;
use glam::{DVec3, DVec4, Vec3};
use mw_graphics::effect::{FrameInputs, SceneEffect};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use std::sync::mpsc;
use wgpu::*;

// 每级三个探针。第 0 级有 96 格，末组的后 32 个线程没有探针。
const FIRST: [u64; 3] = [0, 16384, 20480];
const DIRS: [usize; 3] = [32, 128, 512];
const TASKS: [usize; 3] = [32, 128, 128];
const BYTES: u64 = 3 * 32 * 16;

// 前两个探针只在对角有邻居，最后一个完全没有。坐标分别为 (0,0,0)、(1,1,1)、(2,2,2)。
fn neighbors(p: usize) -> [u32; 8] {
    let mut ids = [u32::MAX; 8];
    if p < 2 {
        ids[0] = p as u32;
        ids[7] = p as u32 + 1;
    }
    ids
}

// 有空方向、全命中、部分和全部穿透，最后一级不会再穿透。
fn sample(level: usize, i: usize) -> [u32; 4] {
    // 最远级让同一个压缩方向碰到空格和多种采样数，同时留出全空的探针。
    if i % 5 == 2 || (level == 2 && i >= 2 * DIRS[2]) {
        return [0; 4];
    }
    let i = i as u32;
    let count = if level == 2 { 1 + i % 7 } else { 4 };
    let passed = if level == 2 { 0 } else { i % 5 };
    let hits = count - passed;
    [
        hits * (i % 101),
        hits * (i % 251),
        hits * (i % 43),
        count | (passed << 16),
    ]
}

fn reference() -> Vec<DVec4> {
    let mut upper = Vec::new();
    for level in (0..3).rev() {
        let width = 8 << level;
        let n = DIRS[level];
        let one = |i: usize| {
            let (p, d) = (i / n, i % n);
            let mut sum = DVec4::ZERO;
            if level < 2 && p < 2 {
                // 以探针中心投到上级坐标，两个对角的权重分别为 (1-f)³ 与 f³。
                let f = if p == 0 { 0.75_f64 } else { 0.25 };
                for (neighbor, weight) in [(p, 1. - f), (p + 1, f)] {
                    let corner = neighbor * n * 4 + d / width * 4 * width + d % width * 2;
                    for k in [0, 1, 2 * width, 2 * width + 1] {
                        let child: DVec4 = upper[corner + k];
                        sum += child.with_w(1.) * (child.w * (weight.powi(3) + 1e-4));
                    }
                }
            }
            let [r, g, b, counts] = sample(level, i);
            let mut light = DVec3::new(r.into(), g.into(), b.into()) / 256.;
            // 空格相当于有一条穿透射线。远处缺数据时，只除以真正命中的条数。
            let total = f64::from((counts & 65535).max(1));
            let passed = if counts == 0 {
                1.
            } else {
                f64::from(counts >> 16)
            };
            let mut valid = total - passed;
            if sum.w > 0. {
                light += sum.truncate() * (passed / sum.w);
                valid += passed;
            }
            (light / valid.max(1.)).extend(valid / total)
        };
        upper = (0..3 * n).map(one).collect();
    }
    upper
}

struct Merge(mpsc::Sender<(Device, Buffer)>);

impl SceneEffect for Merge {
    fn prepare(&mut self, d: &Device, q: &Queue, encoder: &mut CommandEncoder, _: &FrameInputs) {
        let b = Buffers::new(d);
        let pipelines = Pipelines::new(d).merge;
        let groups: [_; 3] = std::array::from_fn(|level| {
            let pipeline = &pipelines[level];
            let shared = [(8, &b.bins), (11, &b.merged)];
            let lower = [shared[0], shared[1], (5, &b.probes), (16, &b.near)];
            let bindings: &[(u32, &Buffer)] = if level == 2 { &shared } else { &lower };
            let entries: Vec<_> = bindings
                .iter()
                .map(|&(binding, buffer)| BindGroupEntry {
                    binding,
                    resource: buffer.as_entire_binding(),
                })
                .collect();
            d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        });
        for (level, first) in FIRST.into_iter().enumerate() {
            let probes = [0_i32, 1, 2].map(|x| [x, x, x, 1]);
            q.write_buffer(&b.probes, first * 16, bytemuck::cast_slice(&probes));
            let near = [0, 1, 2].map(neighbors);
            q.write_buffer(&b.near, first * 32, bytemuck::cast_slice(&near));
            let bins: Vec<_> = (0..3 * DIRS[level]).map(|i| sample(level, i)).collect();
            let offset = level as u64 * u64::from(BINS) * 16;
            q.write_buffer(&b.bins, offset, bytemuck::cast_slice(&bins));
        }
        let result = d.create_buffer(&BufferDescriptor {
            label: None,
            size: 2 * BYTES,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // 第二遍不写入任何新射线，三层都不应留下上一遍的光。
        for offset in [0, BYTES] {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            for level in (0..3).rev() {
                pass.set_pipeline(&pipelines[level]);
                pass.set_bind_group(0, &groups[level], &[]);
                pass.dispatch_workgroups((3 * TASKS[level]).div_ceil(64) as u32, 1, 1);
            }
            drop(pass);
            encoder.copy_buffer_to_buffer(&b.merged, 0, &result, offset, BYTES);
        }
        self.0.send((d.clone(), result)).unwrap();
    }
}

#[test]
fn compressed_merge_matches_full_directions_and_consumes_bins() {
    let Ok(mut gpu) = Renderer::offscreen([32, 32], false) else {
        return;
    };
    gpu.keep_offscreen_target();
    let (send, recv) = mpsc::channel();
    gpu.set_scene_effect("merge", |_| Box::new(Merge(send)))
        .unwrap();
    let frame = Frame {
        eye: Default::default(),
        forward: Vec3::Z,
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    gpu.draw(&frame, &ctx, output, None).unwrap();
    let (device, buffer) = recv.try_recv().expect("合并通道没有执行");
    buffer.map_async(MapMode::Read, .., |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.get_mapped_range(..);
    let values: &[[f32; 4]] = bytemuck::cast_slice(&bytes);
    let expected = reference();
    for (i, want) in expected.iter().enumerate() {
        let got = DVec4::from_array(values[i].map(f64::from));
        assert!(
            got.is_finite() && (got - *want).abs().max_element() < 1e-5,
            "方向 {i}：{got:?}，预期 {want:?}"
        );
        assert_eq!(values[i + expected.len()], [0.; 4], "方向 {i} 残留");
    }
}
