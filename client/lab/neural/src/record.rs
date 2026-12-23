//! [`Upscaler`] 实现：按本帧安排依次下发各步计算。

use crate::gpu::{Buffers, Pipelines};
use crate::plan::{Plan, View};
use crate::{Weights, ARCH};
use mw_graphics::{UpscaleInputs, Upscaler};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

/// 装好权重的网络。
pub struct Neural {
    device: Device,
    queue: Queue,
    pipelines: Pipelines,
    weights: Buffer,
    buffers: Result<Option<Buffers>, String>,
    plan: Plan,
}

/// 两个小滤波器各自的张量，之后是融合门。
fn layout() -> Vec<(String, Vec<usize>)> {
    let mut out = Vec::new();
    for filter in ["still", "motion"] {
        for (layer, shape) in [
            (0, [16, 24, 1, 1]),
            (2, [16, 1, 3, 3]),
            (4, [16, 16, 1, 1]),
            (6, [12, 16, 1, 1]),
        ] {
            out.push((format!("{filter}.net.{layer}.weight"), shape.to_vec()));
            out.push((format!("{filter}.net.{layer}.bias"), vec![shape[0]]));
        }
    }
    for (layer, shape) in [(0, [8, 10]), (2, [1, 8])] {
        out.push((format!("gate.net.{layer}.weight"), shape.to_vec()));
        out.push((format!("gate.net.{layer}.bias"), vec![shape[0]]));
    }
    out
}

fn values(weights: &Weights) -> Result<Vec<f32>, String> {
    if weights.arch != ARCH {
        return Err(format!("不认得的网络结构 {}", weights.arch));
    }
    let layout = layout();
    let borrowed: Vec<(&str, &[usize])> = layout
        .iter()
        .map(|(n, s)| (n.as_str(), s.as_slice()))
        .collect();
    weights.flatten(&borrowed)
}

impl Neural {
    /// 编译管线并上传权重。`linear` 为假时拒绝：网络只在线性亮度画面上训练过。
    /// 调用方应套一层显卡错误域，着色器或设备能力不够时从那里报出来。
    pub fn new(
        device: &Device,
        queue: &Queue,
        weights: &Weights,
        linear: bool,
    ) -> Result<Self, String> {
        if !linear {
            return Err("A模型要高档或最高档光影".into());
        }
        let data = values(weights)?;
        Ok(Self {
            device: device.clone(),
            queue: queue.clone(),
            pipelines: Pipelines::new(device),
            weights: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("neural weights"),
                contents: bytemuck::cast_slice(&data),
                usage: BufferUsages::STORAGE,
            }),
            buffers: Ok(None),
            plan: Plan::default(),
        })
    }

    fn dispatch(
        &self,
        pass: &mut ComputePass<'_>,
        pipeline: &ComputePipeline,
        size: [u32; 2],
        entries: &[(u32, BindingResource<'_>)],
    ) {
        let entries: Vec<_> = entries
            .iter()
            .map(|(binding, resource)| BindGroupEntry {
                binding: *binding,
                resource: resource.clone(),
            })
            .collect();
        let group = self.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(size[0], size[1], 1);
    }
}

impl Upscaler for Neural {
    fn resize(&mut self, _queue: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.plan = Plan::default();
        self.buffers = Ok(None);
        let memory = self.device.push_error_scope(ErrorFilter::OutOfMemory);
        let made = Buffers::new(&self.device, render, display);
        let failed = pollster::block_on(memory.pop());
        self.buffers = match failed {
            Some(e) => Err(format!("显存不够装 A模型：{e}")),
            None => made.map(Some),
        };
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        inputs: &UpscaleInputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let buffers = match &self.buffers {
            Ok(Some(b)) => b,
            Ok(None) => return Err("A模型还没有准备贴图".into()),
            Err(why) => return Err(why.clone()),
        };
        let exposure = inputs.exposure.ok_or("缺少曝光贴图")?;
        let view = View {
            reprojection: inputs.reprojection,
            jitter: inputs.jitter,
            near: inputs.near,
            far: inputs.far,
            reset: inputs.reset,
        };
        let step = self.plan.next(&view, buffers.render, buffers.display);
        let mut params = step.params;
        self.queue
            .write_buffer(&buffers.params[1], 0, bytemuck::bytes_of(&params));
        if step.prime {
            params.flags = [1, 0, 0, 1];
            self.queue
                .write_buffer(&buffers.params[0], 0, bytemuck::bytes_of(&params));
        }
        let look = |t: &Texture| t.create_view(&Default::default());
        let color = look(inputs.color);
        let depth = inputs.depth.create_view(&TextureViewDescriptor {
            aspect: TextureAspect::DepthOnly,
            ..Default::default()
        });
        let motion = look(inputs.motion);
        let reactive = look(inputs.reactive);
        let exposure = look(exposure);
        let result = look(inputs.result);
        let (old, new) = (
            &buffers.outputs[1 - step.output],
            &buffers.outputs[step.output],
        );
        let low = buffers.render.map(|v| v.div_ceil(8));
        let high = buffers.grid.map(|v| v.div_ceil(8));
        let frame = buffers.params[1].as_entire_binding();
        let history = buffers.history.as_entire_binding();
        let exposures = buffers.exposure.as_entire_binding();
        let features = buffers.features.as_entire_binding();
        let weights = self.weights.as_entire_binding();
        let mid = buffers.mid.as_entire_binding();
        let p = &self.pipelines;
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("neural upscale"),
            timestamp_writes: None,
        });
        self.dispatch(
            &mut pass,
            &p.expose,
            [1, 1],
            &[
                (0, frame.clone()),
                (5, BindingResource::TextureView(&exposure)),
                (7, exposures.clone()),
            ],
        );
        self.dispatch(
            &mut pass,
            &p.convert,
            low,
            &[
                (0, frame.clone()),
                (1, BindingResource::TextureView(&color)),
                (2, BindingResource::TextureView(&depth)),
                (3, BindingResource::TextureView(&motion)),
                (4, BindingResource::TextureView(&reactive)),
                (5, BindingResource::TextureView(&exposure)),
                (6, history.clone()),
            ],
        );
        let still = |params: &Buffer, pass: &mut ComputePass<'_>| {
            self.dispatch(
                pass,
                &p.still,
                high,
                &[
                    (0, params.as_entire_binding()),
                    (1, history.clone()),
                    (2, exposures.clone()),
                    (3, buffers.states.as_entire_binding()),
                    (4, features.clone()),
                ],
            );
        };
        if step.prime {
            still(&buffers.params[0], &mut pass);
        }
        if step.moving {
            self.dispatch(
                &mut pass,
                &p.moving,
                high,
                &[
                    (0, frame.clone()),
                    (1, history.clone()),
                    (2, exposures.clone()),
                    (4, features.clone()),
                ],
            );
        } else {
            still(&buffers.params[1], &mut pass);
        }
        self.dispatch(
            &mut pass,
            &p.layer1,
            high,
            &[
                (0, frame.clone()),
                (1, features.clone()),
                (2, weights.clone()),
                (3, buffers.first.as_entire_binding()),
            ],
        );
        self.dispatch(
            &mut pass,
            &p.layer2,
            high,
            &[
                (0, frame.clone()),
                (1, features.clone()),
                (2, weights.clone()),
                (4, buffers.first.as_entire_binding()),
                (5, mid.clone()),
            ],
        );
        self.dispatch(
            &mut pass,
            &p.compose,
            high,
            &[
                (0, frame.clone()),
                (1, features),
                (2, weights),
                (3, mid),
                (4, exposures),
                (5, old.as_entire_binding()),
                (6, new.as_entire_binding()),
                (7, BindingResource::TextureView(&result)),
            ],
        );
        drop(pass);
        Ok(None)
    }
}
