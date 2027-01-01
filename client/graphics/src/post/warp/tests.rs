//! 畸变、鱼眼裁切与 TAA 抖动重建的离屏棋盘格数值核对。

use super::*;
use crate::device::Screen;
use crate::optics::lenses::{halton_jitter, warp_uv, OpticalDesign};
use crate::upscale::Method;

const SIZE: [u32; 2] = [128, 128];

struct WarpBench {
    s: Screen,
    warp: Warp,
}

impl WarpBench {
    fn new() -> Option<Self> {
        let s = Screen::open(None, SIZE, false, Method::General).ok()?;
        let warp = Warp::new(&s.device, TextureFormat::Rgba8Unorm);
        Some(Self { s, warp })
    }

    fn render(
        &mut self,
        optical: &OpticalLens,
        fovy: f32,
        jitter: [f32; 2],
        pixel: impl Fn(f32, f32) -> [u8; 4],
    ) -> Vec<[u8; 4]> {
        let (device, queue) = (&self.s.device, &self.s.queue);
        self.warp.fit(device, SIZE);
        let staged_tex = device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let data: Vec<u8> = (0..SIZE[1])
            .flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)))
            .flat_map(|(x, y)| pixel(x as f32 + 0.5, y as f32 + 0.5))
            .collect();
        queue.write_texture(
            staged_tex.as_image_copy(),
            &data,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE[0] * 4),
                rows_per_image: None,
            },
            staged_tex.size(),
        );
        let out_tex = device.create_texture(&TextureDescriptor {
            label: None,
            size: staged_tex.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let buf = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(SIZE[0] * SIZE[1] * 4),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        // 复用 Warp 内部管线直接从测试纹理采样，确保与真实渲染路径一致。
        let res = optical.resolved();
        let aspect = SIZE[0] as f32 / SIZE[1] as f32;
        let fit_scale = if res.fisheye == FisheyeKind::None {
            radial_fit_scale(aspect, res.k1, res.k2, res.k3)
        } else {
            1.0
        };
        let t = self.warp.targets.as_ref().unwrap();
        let wants_taa = matches!(optical.recon, WarpRecon::Auto | WarpRecon::TaaJitter);
        let blend = if wants_taa && self.warp.has_history {
            self.warp.settled_frames = (self.warp.settled_frames + 1).min(15);
            (self.warp.settled_frames as f32 / (self.warp.settled_frames as f32 + 1.0)).min(0.875)
        } else {
            self.warp.settled_frames = 0;
            0.0
        };
        let values = [
            aspect,
            (fovy * 0.5).tan(),
            res.k1,
            res.k2,
            res.k3,
            fit_scale,
            res.lateral_ca,
            res.fisheye.as_f32(),
            f32::from(u8::from(optical.fisheye_crop == FisheyeCrop::MatchWidth)),
            blend,
            jitter[0],
            jitter[1],
            res.soft_focus,
            SIZE[0] as f32,
            SIZE[1] as f32,
            0.0,
        ];
        queue.write_buffer(&self.warp.params, 0, bytemuck::cast_slice(&values));
        let staged_view = staged_tex.create_view(&Default::default());
        let prev = if blend > 0.0 {
            &t.history[self.warp.turn]
        } else {
            &self.warp.blank
        };
        let clear = LoadOp::Clear(Color::BLACK);
        let group = self.warp.group(device, &staged_view, prev);
        let out_view = out_tex.create_view(&Default::default());
        if wants_taa {
            let next = 1 - self.warp.turn;
            let hist = &t.history[next];
            fill(&mut enc, &self.warp.pipeline, &group, hist, clear);
            let copy = self.warp.group(device, hist, &self.warp.blank);
            fill(&mut enc, &self.warp.copy_pipeline, &copy, &out_view, clear);
            self.warp.turn = next;
            self.warp.has_history = true;
        } else {
            fill(&mut enc, &self.warp.pipeline, &group, &out_view, clear);
            self.warp.has_history = false;
        }
        enc.copy_texture_to_buffer(
            out_tex.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buf,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE[0] * 4),
                    rows_per_image: None,
                },
            },
            out_tex.size(),
        );
        queue.submit([enc.finish()]);
        buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let bytes = buf.slice(..).get_mapped_range();
        bytes.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
    }
}

fn gradient(x: f32, y: f32) -> [u8; 4] {
    let u = (x / SIZE[0] as f32).clamp(0.0, 1.0);
    let v = (y / SIZE[1] as f32).clamp(0.0, 1.0);
    [
        (u * 255.0).round() as u8,
        (v * 255.0).round() as u8,
        128,
        255,
    ]
}

#[test]
fn checkerboard_barrel_pincushion_mustache_match_theory() {
    let Some(mut b) = WarpBench::new() else {
        return;
    };
    let fovy = 70.0f32.to_radians();
    for (k1, k2) in [(-0.28, 0.0), (0.22, 0.0), (-0.26, 0.20)] {
        let lens = OpticalLens {
            enabled: true,
            preset_id: 0,
            design: OpticalDesign::AsphericPrime,
            distortion_k1: k1,
            distortion_k2: k2,
            recon: WarpRecon::FinalStretch,
            ..Default::default()
        };
        let img = b.render(&lens, fovy, [0.0, 0.0], gradient);
        let res = lens.resolved();
        for (px, py) in [(20, 20), (108, 64), (64, 16), (96, 96)] {
            let uv = [
                (px as f32 + 0.5) / SIZE[0] as f32,
                (py as f32 + 0.5) / SIZE[1] as f32,
            ];
            let expected = warp_uv(uv, 1.0, (fovy * 0.5).tan(), &res, lens.fisheye_crop, 0.0)
                .expect("in bounds");
            let got = img[(py * SIZE[0] + px) as usize];
            let er = (expected[0] * 255.0).round() as u8;
            let eg = (expected[1] * 255.0).round() as u8;
            assert!(
                got[0].abs_diff(er) <= 4 && got[1].abs_diff(eg) <= 4,
                "k1={k1} k2={k2} ({px},{py}): got={got:?} exp=({er},{eg})"
            );
        }
    }
}

#[test]
fn fisheye_equidistant_and_orthographic_crops_match_theory() {
    let Some(mut b) = WarpBench::new() else {
        return;
    };
    let fovy = 75.0f32.to_radians();
    let ortho_match = OpticalLens {
        enabled: true,
        preset_id: 0,
        fisheye: FisheyeKind::Orthographic,
        fisheye_crop: FisheyeCrop::MatchWidth,
        recon: WarpRecon::FinalStretch,
        ..Default::default()
    };
    let img = b.render(&ortho_match, fovy, [0.0, 0.0], gradient);
    // 匹配横宽时四角在正射鱼眼单位圆外，应裁成黑色。
    assert_eq!(img[0][0], 0);
    assert_eq!(img[0][1], 0);

    let eq_fill = OpticalLens {
        fisheye: FisheyeKind::Equidistant,
        fisheye_crop: FisheyeCrop::FillCorners,
        ..ortho_match
    };
    let fill_img = b.render(&eq_fill, fovy, [0.0, 0.0], gradient);
    assert!(fill_img[0][2] > 100, "FillCorners corner must be lit");
}

#[test]
fn taa_jitter_reconstruction_beats_final_stretch_at_center() {
    let Some(mut b) = WarpBench::new() else {
        return;
    };
    let fovy = 70.0f32.to_radians();
    let fine = |x: f32, y: f32| {
        let wave = ((x * 0.45 * std::f32::consts::PI).sin()
            * (y * 0.45 * std::f32::consts::PI).sin())
            * 0.5
            + 0.5;
        let v = (wave * 255.0).round() as u8;
        [v, v, v, 255]
    };
    let stretch = OpticalLens {
        enabled: true,
        preset_id: 0,
        distortion_k1: -0.35,
        recon: WarpRecon::FinalStretch,
        ..Default::default()
    };
    let taa = OpticalLens {
        recon: WarpRecon::TaaJitter,
        ..stretch
    };
    let single = b.render(&stretch, fovy, [0.0, 0.0], fine);
    b.warp.reset();
    let mut accum = Vec::new();
    for frame in 0..8 {
        let j = halton_jitter(frame);
        accum = b.render(&taa, fovy, j, |x, y| fine(x + j[0], y + j[1]));
    }
    let res = taa.resolved();
    let center_mae = |img: &[[u8; 4]]| {
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        for y in 44..84 {
            for x in 44..84 {
                let uv = [
                    (x as f32 + 0.5) / SIZE[0] as f32,
                    (y as f32 + 0.5) / SIZE[1] as f32,
                ];
                let s = warp_uv(uv, 1.0, (fovy * 0.5).tan(), &res, taa.fisheye_crop, 0.0).unwrap();
                let truth = fine(s[0] * SIZE[0] as f32, s[1] * SIZE[1] as f32)[0] as f32;
                let got = img[(y * SIZE[0] + x) as usize][0] as f32;
                sum += (got - truth).abs();
                count += 1.0;
            }
        }
        sum / count
    };
    let stretch_err = center_mae(&single);
    let taa_err = center_mae(&accum);
    assert!(
        taa_err < stretch_err,
        "taa_err={taa_err} should beat stretch_err={stretch_err}"
    );
}

#[test]
fn a_rectilinear_lens_never_crops_an_individual_color_channel() {
    let Some(mut b) = WarpBench::new() else {
        return;
    };
    let lens = OpticalLens {
        enabled: true,
        preset_id: 0,
        lateral_ca: 0.02,
        ..Default::default()
    };
    let img = b.render(&lens, 1., [0., 0.], |_, _| [255; 4]);
    assert!(img.iter().all(|p| p[..3] == [255; 3]));
}
