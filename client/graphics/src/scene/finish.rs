//! 主通道之后的两步：时域超分，以及把画面写到窗口。
use crate::lens::{LensGpu, LensInputs, LensRack, Metering};
use crate::motion::Movers;
use crate::post::blur::Detail;
use crate::post::blur::{Blur, Shot};
use crate::post::{shutter, Look, Shade};
use crate::shading::DepthBlur;
use crate::upscale::Inputs;
use crate::view::{Lens, Step, View, NEAR};
use crate::voxel::effects::Effects;
use crate::{Frame, Renderer};
use wgpu::*;

mod optics;

/// 玩的时候景深对焦最近按这么多格算：在屋里看脚边，对面的墙也是清楚的。
const PLAY_FOCUS: f32 = 8.;

impl LensRack {
    /// 镜头设置要不要在场景画完之后读深度：决定主通道留不留深度。
    pub(super) fn reads_depth(&self) -> bool {
        let s = &self.settings;
        s.basic.depth_of_field != DepthBlur::Off || s.optics.any()
    }
}

impl Renderer {
    /// 把场景颜色写到窗口：线性亮度走后处理，其余直接铺。`upscaled` 时读放大后的结果，
    /// `wide` 表示它是显示空间的宽格式。
    pub(super) fn finish(
        &mut self,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        (upscaled, wide): (bool, bool),
        (delta_ms, frame, view, lens): (f32, &Frame<'_>, &View, &Lens),
    ) {
        self.draw_scene(
            encoder,
            target,
            (upscaled, wide),
            (delta_ms, frame, view, lens),
        );
        self.shade_plain(encoder, target);
    }

    /// 不走后处理的画面单独乘暗角。
    fn shade_plain(&mut self, encoder: &mut CommandEncoder, target: &TextureView) {
        let strength = self.lens.settings.basic.vignette;
        if self.stage.post.is_some() || strength <= 0. {
            return;
        }
        let s = &self.screen;
        let window = self.stage.window_format();
        let shade = self
            .stage
            .vignette
            .get_or_insert_with(|| Shade::new(&s.device, window));
        shade.draw(&s.queue, encoder, target, strength);
    }

    fn draw_scene(
        &mut self,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        (upscaled, wide): (bool, bool),
        (delta_ms, frame, view, lens): (f32, &Frame<'_>, &View, &Lens),
    ) {
        let settings = self.lens.settings;
        let basic = settings.basic;
        let sky = settings
            .optics
            .any()
            .then(|| self.lens_frame(frame, view, lens));
        let far = lens.far;
        let window_format = self.stage.window_format();
        let quality = self.stage.quality();
        let stage = &mut self.stage;
        let t = &stage.targets;
        let temporal = t.temporal.as_ref().filter(|_| upscaled);
        let finished = temporal.map(|i| &i.result).or(t.scene.as_ref());
        let Some(image) = finished else { return };
        let s = &self.screen;
        let Some(post) = &mut stage.post else {
            stage
                .blit
                .draw(&s.device, encoder, &image.view, target, wide);
            return;
        };
        let effects = self.voxel.as_ref().map(|v| v.effects).unwrap_or_default();
        let film = self.voxel.as_ref().is_some_and(|v| v.caps().deferred);
        let look = Look {
            bloom: Look::glow(basic.glow, self.glow && effects.has(Effects::BLOOM)),
            // 关光晕也照样适应明暗；最高档的明暗差有几百倍，离不开自动曝光。
            metering: effects.has(Effects::EXPOSURE),
            film,
            exposure: basic.exposure,
            locked: basic.metering == Metering::Locked,
            vignette: basic.vignette,
            camera: basic.camera,
        };
        if s.present_mode().is_none() {
            // 离屏截图只画一两帧，曝光直接到位，结果才可重复。
            post.reset();
        }
        // 镜头里开了景深就按它的；否则沿用原有开关，只有最高档有。
        let mode = match basic.depth_of_field {
            DepthBlur::Off if film => self.depth_blur,
            mode => mode,
        };
        // 多重采样的深度读不了，这时不做景深。
        let depth = (t.depth.texture.sample_count() == 1).then_some(&t.depth.view);
        let input = shutter::Input {
            lens,
            settings,
            quality,
            request: self.quality_request,
            delta_ms,
            color: &image.view,
            motion: temporal.map(|i| &i.motion.view),
            depth,
        };
        let integrated = post.shutter.draw(&s.device, &s.queue, encoder, input);
        let source = integrated.as_ref().unwrap_or(&image.view);
        let amount = basic.blur_amount.clamp(0., 4.);
        let mut color = None;
        match depth.filter(|_| mode != DepthBlur::Off && amount > 0.) {
            Some(depth) => {
                let detail = Detail::of(settings.quality);
                if post.blur.is_none() {
                    match crate::guarded(&s.device, || Blur::new(&s.device, detail)) {
                        Ok(blur) => post.blur = Some(blur),
                        Err(e) => {
                            eprintln!("景深不可用，已关闭：{e}");
                            self.depth_blur = DepthBlur::Off;
                            self.lens.settings.basic.depth_of_field = DepthBlur::Off;
                        }
                    }
                }
                if let Some(blur) = post.blur.as_mut() {
                    blur.set_detail(detail);
                    // 在水里时按水后面的东西对焦：头顶的水面近在眼前，看的却是它映出和透出的东西。
                    // 水里本来就看不远，再虚就什么都看不清了。
                    let sunk = self.voxel.as_ref().and_then(|v| v.depth_behind_water());
                    let shot = Shot {
                        color: source,
                        depth: sunk.as_ref().unwrap_or(depth),
                        far,
                        open: match (&sunk, mode) {
                            (Some(_), DepthBlur::Photo) => [0.3, 0.3],
                            (Some(_), _) => [0.3, 0.],
                            // 前景虚得轻些：近处的水纹和花草是画面的一部分，虚满了只剩色块。
                            (None, DepthBlur::Photo) => [1., 0.4],
                            (None, _) => [1., 0.],
                        },
                        closest: match (&sunk, mode, basic.focus_distance) {
                            (None, DepthBlur::Background, None) => PLAY_FOCUS,
                            _ => 0.,
                        },
                        focus: basic.focus_distance,
                        amount,
                        size: s.size,
                        delta_ms,
                    };
                    color = Some(blur.draw(&s.device, &s.queue, encoder, &shot));
                }
            }
            None => post.blur = None,
        }
        let color = color.as_ref().unwrap_or(source);
        post.meter(&s.device, &s.queue, encoder, color, s.size, look, delta_ms);
        // 叠加光在测光之后画，不会反过来影响曝光。
        let light = sky.and_then(|(frame, sky)| {
            let inputs = LensInputs {
                frame,
                delta_ms,
                settings,
                color: Some(color),
                depth,
                exposure: Some(post.exposure_view()),
                sky,
                visibility: None,
                highlights: None,
            };
            let mut gpu = LensGpu {
                device: &s.device,
                queue: &s.queue,
                encoder: &mut *encoder,
            };
            self.lens.run(&mut gpu, inputs).light
        });
        if settings.optical.warp_active() {
            if post.warp.is_none() {
                post.warp = Some(crate::post::warp::Warp::new(&s.device, window_format));
            }
            let staged = post.warp.as_mut().and_then(|warp| {
                warp.fit(&s.device, s.size);
                warp.staged_view().cloned()
            });
            if let Some(staged) = staged {
                post.compose(&s.device, encoder, (color, &staged), light.as_ref());
                if let Some(warp) = post.warp.as_mut() {
                    warp.draw(
                        &s.device,
                        &s.queue,
                        encoder,
                        target,
                        s.size,
                        lens.fovy,
                        [0., 0.],
                        false,
                        &settings.optical,
                    );
                }
                return;
            }
        } else {
            post.warp = None;
        }
        post.compose(&s.device, encoder, (color, target), light.as_ref());
    }

    /// 写运动信息并放大。返回结果是否可用；不可用时这一帧直接拉伸，之后改用普通放大。
    pub(super) fn upscale(
        &mut self,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        lens: &Lens,
        (step, delta_ms): (&Step, f32),
    ) -> bool {
        let s = &self.screen;
        let sharpness = self.stage.quality().sharpness;
        let exposure = self.stage.post.as_ref().map(|p| p.exposure().clone());
        let Some((kit, t)) = self.stage.kit() else {
            return false;
        };
        let (Some(images), Some(scene)) = (&t.temporal, &t.scene) else {
            return false;
        };
        let movers = Movers {
            mesh: &self.mesh,
            cubes: &self.moving,
            voxels: self.voxel.as_ref().filter(|v| v.has_chunks()),
            mirrors: self
                .voxel
                .as_ref()
                .filter(|v| v.mirrors_movers())
                .map(|_| &scene.view),
        };
        kit.motion.record(
            &s.device,
            &s.queue,
            encoder,
            (&t.depth.view, images),
            &step.reprojection,
            &movers,
        );
        let inputs = Inputs {
            color: &scene.texture,
            exposure: exposure.as_ref(),
            depth: &t.depth.texture,
            motion: &images.motion.texture,
            reactive: &images.reactive.texture,
            result: &images.result.texture,
            moving: step.reprojection.eye[..3] != step.reprojection.eye_was[..3]
                || step.reprojection.now != step.reprojection.was,
            reprojection: step.reprojection.world,
            jitter: step.jitter.to_array(),
            near: NEAR,
            far: lens.far,
            fovy: lens.fovy,
            delta_ms,
            sharpness,
            reset: step.reset,
        };
        #[cfg(feature = "training-capture")]
        if let Some(probe) = &mut self.probe {
            probe.record(&s.device, encoder, earlier, &inputs);
        }
        match kit.upscaler.record(encoder, &inputs) {
            Ok(None) => true,
            Ok(Some(own)) => {
                // 已录的部分先收尾，后面的内容录进新的编码器。
                let rest = s.device.create_command_encoder(&Default::default());
                earlier.push(std::mem::replace(encoder, rest).finish());
                earlier.push(own);
                kit.upscaler.after_native(encoder);
                true
            }
            Err(why) => {
                self.stage.fail(why);
                false
            }
        }
    }
}
