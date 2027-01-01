//! 可选硬件设备、离屏计算管线和命中回读。
use std::sync::mpsc;
use std::time::Duration;

use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

use crate::geometry::Geometry;
use crate::reference::{Hit, Ray};

const RAY_QUERY: Features = Features::EXPERIMENTAL_RAY_QUERY;

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pipeline: ComputePipeline,
    pub geometry: Geometry,
}

impl Gpu {
    pub fn connect(without_query: bool) -> Result<Self, String> {
        let instance = Instance::new(InstanceDescriptor {
            backends: Backends::VULKAN,
            ..InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .map_err(|e| format!("离屏适配器不可用：{e}"))?;
        let info = adapter.get_info();
        if info.device_type == DeviceType::Cpu {
            return Err(format!("{:?} 仅发现软件适配器", info.backend));
        }
        let features = if without_query {
            adapter.features() - RAY_QUERY
        } else {
            adapter.features()
        };
        if !features.contains(RAY_QUERY) {
            let reason = if without_query {
                "已屏蔽查询能力"
            } else {
                "缺少查询能力"
            };
            return Err(format!("{:?} {:04x} {reason}", info.backend, info.device));
        }
        let (device, queue) =
            pollster::block_on(
                adapter.request_device(&DeviceDescriptor {
                    required_features: RAY_QUERY,
                    required_limits: Limits::downlevel_defaults()
                        .using_acceleration_structure_values(adapter.limits()),
                    // SAFETY: 此离屏样例接受实验 API 的风险，通过校验输入的接口提交固定场景。
                    experimental_features: unsafe { ExperimentalFeatures::enabled() },
                    ..Default::default()
                }),
            )
            .map_err(|e| format!("无法建立射线查询设备：{e}"))?;
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("chunk ray query"),
            source: ShaderSource::Wgsl(include_str!("query.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("trace chunk rays"),
            module: &shader,
            entry_point: Some("main"),
            layout: None,
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(error) = pollster::block_on(validation.pop()) {
            return Err(format!("射线查询管线校验失败：{error}"));
        }

        println!(
            "路径=hardware 后端={:?} 设备={:04x} 驱动={}",
            info.backend, info.device, info.driver_info
        );
        Ok(Self {
            device,
            queue,
            pipeline,
            geometry: Geometry::default(),
        })
    }

    pub fn trace(&self, rays: &[Ray]) -> Result<Vec<Hit>, String> {
        let device = &self.device;
        let size = (size_of::<Hit>() * rays.len()) as u64;
        let rays_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("chunk rays"),
            contents: bytemuck::cast_slice(rays),
            usage: BufferUsages::STORAGE,
        });
        let buffer = |label, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let hits = buffer("chunk hits", BufferUsages::STORAGE | BufferUsages::COPY_SRC);
        let read = buffer(
            "chunk hits readback",
            BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        );
        let tlas = self.geometry.tlas.as_ref().ok_or("尚未构建区块场景")?;
        let bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("chunk ray bindings"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: tlas.as_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: rays_buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: hits.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("query chunk ray scene"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups((rays.len() as u32).div_ceil(64), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&hits, 0, &read, 0, size);

        let submission = self.queue.submit([encoder.finish()]);
        let (send, receive) = mpsc::channel();
        let slice = read.slice(..);
        slice.map_async(MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        wait(device, submission)?;
        receive
            .recv_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let view = slice.get_mapped_range();
        let result = bytemuck::cast_slice(&view).to_vec();
        drop(view);
        read.unmap();
        Ok(result)
    }
}

pub fn wait(device: &Device, submission: SubmissionIndex) -> Result<(), String> {
    device
        .poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(10)),
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}
