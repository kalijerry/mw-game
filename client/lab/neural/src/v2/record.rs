//! V2 每帧命令录制：基于 2 个半分辨率复用池（`A0`/`A1`）与 `latent[now]` 临时复用完成零冲突推理。

use crate::v2::buffers::BuffersV2;
use crate::v2::build::{FrameV2, GatedPipelines, TsrV2};
use mw_graphics::{Guides, UpscaleInputs as Inputs, Upscaler};
use wgpu::*;

impl TsrV2 {
    fn dispatch(
        &self,
        pass: &mut ComputePass<'_>,
        pipeline: &ComputePipeline,
        size: [u32; 2],
        resources: &[BindingResource<'_>],
    ) {
        let entries: Vec<_> = resources
            .iter()
            .enumerate()
            .map(|(binding, resource)| BindGroupEntry {
                binding: binding as u32,
                resource: resource.clone(),
            })
            .collect();
        let group = self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("tsr v2"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(size[0].div_ceil(8), size[1].div_ceil(8), 1);
    }

    fn run_gated<'a>(
        &self,
        pass: &mut ComputePass<'_>,
        blocks: &[GatedPipelines],
        size_buf: &Buffer,
        extent: [u32; 2],
        mut src: &'a Buffer,
        mut dst: &'a Buffer,
    ) -> &'a Buffer {
        for block in blocks {
            self.dispatch(
                pass,
                &block.pipeline,
                extent,
                &[
                    size_buf.as_entire_binding(),
                    block.weights.as_entire_binding(),
                    src.as_entire_binding(),
                    dst.as_entire_binding(),
                ],
            );
            std::mem::swap(&mut src, &mut dst);
        }
        src
    }
}

impl Upscaler for TsrV2 {
    fn resize(&mut self, queue: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.images = Err("V2 网络尺寸变化".into());
        self.primed = false;
        if display
            .iter()
            .zip(render)
            .any(|(&d, r)| (r * 2).abs_diff(d) > 1)
        {
            self.images = Err("V2 网络只支持 50% 渲染比例".into());
            return;
        }
        if let Some(general) = &mut self.general {
            general.resize(queue, render, render.map(|v| v * 2));
        }
        self.images = BuffersV2::new(&self.device, self.widths, self.correct, render, display);
        if let Ok(images) = &self.images {
            queue.write_buffer(
                &self.sizes[0],
                0,
                bytemuck::cast_slice(&[images.levels[1], images.levels[2]]),
            );
            queue.write_buffer(
                &self.sizes[1],
                0,
                bytemuck::cast_slice(&[images.levels[2], images.levels[2]]),
            );
        }
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let images: &BuffersV2 = self.images.as_ref().map_err(Clone::clone)?;
        let exposure = i.exposure.ok_or("V2 网络要线性亮度和曝光")?;
        if let (Some(general), Some(gen_tex)) = (&mut self.general, &images.general) {
            let sub = Inputs {
                result: gen_tex,
                sharpness: 0.,
                ..*i
            };
            if general.record(encoder, &sub)?.is_some() {
                return Err("通用超分用了单独命令缓冲，接不上 V2 网络".into());
            }
        }
        let reset = i.reset || !self.primed;
        let frame = FrameV2 {
            render: images.render,
            display: images.display,
            half_size: images.levels[1],
            jitter: i.jitter,
            near: i.near,
            far: i.far,
            reset: reset.into(),
            pad: 0,
        };
        self.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        let view = |t: &Texture| t.create_view(&Default::default());
        let [color, exposure_v, depth, motion, reactive, result] =
            [i.color, exposure, i.depth, i.motion, i.reactive, i.result].map(view);
        let gen_view = images.general.as_ref().map(view);
        let (now, before) = (self.turn, 1 - self.turn);
        let [l0, l1, l2] = images.levels;
        let tex = BindingResource::TextureView;
        let [a0, a1] = [&images.arenas[0], &images.arenas[1]];
        let lat_prev = &images.latent[before];
        let lat_now = &images.latent[now];

        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("tsr v2"),
            timestamp_writes: None,
        });
        // 1) 扩张运动与对数深度对（P0）。
        self.dispatch(
            &mut pass,
            &self.dilate,
            l0,
            &[
                self.frame.as_entire_binding(),
                tex(&depth),
                tex(&motion),
                images.motion.as_entire_binding(),
                images.depth_pair.as_entire_binding(),
            ],
        );
        // 2) 融合 stem -> 3) enc1（确保最终 x1 落在 A1）。
        let (stem_dst, enc1_other) = if self.enc1.len().is_multiple_of(2) {
            (a1, a0)
        } else {
            (a0, a1)
        };
        let mut stem_res = vec![
            self.frame.as_entire_binding(),
            tex(&color),
            tex(&exposure_v),
            tex(&reactive),
            images.history[before].as_entire_binding(),
            images.motion.as_entire_binding(),
            images.depth_pair.as_entire_binding(),
            lat_prev.as_entire_binding(),
            self.stem.weights.as_entire_binding(),
            stem_dst.as_entire_binding(),
        ];
        if let Some(gv) = &gen_view {
            stem_res.push(tex(gv));
        }
        self.dispatch(&mut pass, &self.stem.pipeline, l1, &stem_res);
        let x1 = self.run_gated(
            &mut pass,
            &self.enc1,
            &self.sizes[0],
            l1,
            stem_dst,
            enc1_other,
        );
        debug_assert!(std::ptr::eq(x1, a1));

        // 4) pool -> enc2_proj -> enc2（复用空闲的 latent[now]，最终 x2 落在 latent[now]）。
        let (p2_dst, t2_dst) = if self.enc2.len() % 2 == 1 {
            (lat_now, a0)
        } else {
            (a0, lat_now)
        };
        let enc2_other = if std::ptr::eq(t2_dst, lat_now) {
            a0
        } else {
            lat_now
        };
        self.dispatch(
            &mut pass,
            &self.pool,
            l2,
            &[
                self.sizes[0].as_entire_binding(),
                x1.as_entire_binding(),
                p2_dst.as_entire_binding(),
            ],
        );
        self.dispatch(
            &mut pass,
            &self.enc2_proj.pipeline,
            l2,
            &[
                self.sizes[1].as_entire_binding(),
                self.enc2_proj.weights.as_entire_binding(),
                p2_dst.as_entire_binding(),
                p2_dst.as_entire_binding(),
                t2_dst.as_entire_binding(),
            ],
        );
        let x2 = self.run_gated(
            &mut pass,
            &self.enc2,
            &self.sizes[1],
            l2,
            t2_dst,
            enc2_other,
        );
        debug_assert!(std::ptr::eq(x2, lat_now));

        // 5) merge2: (x1=A1, x2=latent[now]) -> A0; dec2 (1 block): A0 -> A1 (y2)。
        self.dispatch(
            &mut pass,
            &self.merge2.pipeline,
            l1,
            &[
                self.sizes[0].as_entire_binding(),
                self.merge2.weights.as_entire_binding(),
                x1.as_entire_binding(),
                x2.as_entire_binding(),
                a0.as_entire_binding(),
            ],
        );
        let y2 = self.run_gated(&mut pass, &self.dec2, &self.sizes[0], l1, a0, a1);
        debug_assert!(std::ptr::eq(y2, a1));

        // 6) 更新递归 8 通道潜在状态：读 y2(A1)、latent[before] -> 写 latent[now]。
        self.dispatch(
            &mut pass,
            &self.latent.pipeline,
            l1,
            &[
                self.frame.as_entire_binding(),
                self.latent.weights.as_entire_binding(),
                y2.as_entire_binding(),
                images.motion.as_entire_binding(),
                lat_prev.as_entire_binding(),
                lat_now.as_entire_binding(),
            ],
        );

        // 7) 逐像素 compose (P0)：双线性采样 y2(A1) + 本像素局部线索 -> history[now] + result。
        let mut comp_res = vec![
            self.frame.as_entire_binding(),
            tex(&color),
            tex(&exposure_v),
            tex(&reactive),
            self.compose.weights.as_entire_binding(),
            y2.as_entire_binding(),
            images.motion.as_entire_binding(),
            images.depth_pair.as_entire_binding(),
            images.history[before].as_entire_binding(),
            images.history[now].as_entire_binding(),
            tex(&result),
        ];
        if let Some(gv) = &gen_view {
            comp_res.push(tex(gv));
        }
        self.dispatch(&mut pass, &self.compose.pipeline, l0, &comp_res);
        drop(pass);
        self.turn = before;
        self.primed = true;
        Ok(None)
    }

    fn guides(&self) -> Option<Guides<'_>> {
        self.general.as_ref().and_then(|g| g.guides())
    }
}
