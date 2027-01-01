//! Look 预设、`.cube` 3D LUT 安全校验及 GPU 端浦肯野/调色/HDR/LUT 数值核对。

use super::*;
use crate::device::Screen;
use crate::post::{Output, Post};
use crate::targets;
use crate::upscale::Method;
use wgpu::*;

fn half(v: f32) -> u16 {
    half_from_f32(v)
}

fn half_from_f32(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mant = bits & 0x7fffff;
    if exp <= 0 {
        sign
    } else if exp >= 31 {
        sign | 0x7c00
    } else {
        sign | ((exp as u16) << 10) | ((mant >> 13) as u16)
    }
}

pub(in crate::post) fn render_rgb(
    post: &mut Post,
    s: &Screen,
    look: crate::post::Look,
    ext: &LookSettings,
    rgb: [f32; 3],
) -> Vec<[u8; 3]> {
    let size = [64u32, 64u32];
    let (device, queue) = (&s.device, &s.queue);
    let make = |format, usage| {
        targets::texture(device, "look_t", size, Output { format, samples: 1 }, usage)
    };
    let from = make(
        TextureFormat::Rgba16Float,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let to = make(TextureFormat::Rgba8Unorm, TextureUsages::COPY_SRC);
    let px: Vec<u16> = (0..(size[0] * size[1]))
        .flat_map(|_| [half(rgb[0]), half(rgb[1]), half(rgb[2]), half(1.0)])
        .collect();
    queue.write_texture(
        from.as_image_copy(),
        bytemuck::cast_slice(&px),
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0] * 8),
            rows_per_image: None,
        },
        from.size(),
    );
    let buf = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(size[0] * size[1] * 4),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let from_v = from.create_view(&Default::default());
    let to_v = to.create_view(&Default::default());
    let mut enc = device.create_command_encoder(&Default::default());
    post.meter(device, queue, &mut enc, &from_v, size, look, 16.0);
    post.finish_frame(
        device,
        queue,
        &mut enc,
        (&from_v, &to_v),
        size,
        None,
        ext,
        &crate::optics::OpticalLens::default(),
        1.0,
    );
    enc.copy_texture_to_buffer(
        to.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buf,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: None,
            },
        },
        to.size(),
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let mapped = buf.slice(..).get_mapped_range();
    mapped.chunks(4).map(|p| [p[0], p[1], p[2]]).collect()
}

#[test]
fn ten_presets_exist_and_natural_is_neutral() {
    assert_eq!(PRESETS.len(), 10);
    assert!(LookSettings::default().is_neutral());
    assert!(preset_params(LookPresetId::Natural).is_neutral());
    for id in &LookPresetId::ALL[1..9] {
        assert!(!preset_params(*id).is_neutral());
    }
    let mut s = LookSettings {
        preset: LookPresetId::CinemaTeal,
        ..Default::default()
    };
    assert!(!s.is_neutral());
    s.strength = 0.0;
    assert!(s.is_neutral());
}

#[test]
fn cube_parser_rejects_malformed_and_oversized_inputs() {
    let swap_rb = "TITLE \"swap\"\nLUT_3D_SIZE 2\n\
        0 0 0\n0 0 1\n0 1 0\n0 1 1\n\
        1 0 0\n1 0 1\n1 1 0\n1 1 1\n";
    let lut = cube::parse_cube_lut(swap_rb).expect("valid 2x2x2");
    assert_eq!(lut.sample([1.0, 0.25, 0.0]), [0.0, 0.25, 1.0]);

    assert!(matches!(
        cube::parse_cube_lut("LUT_1D_SIZE 4\n0 0 0\n"),
        Err(CubeLutError::Unsupported1D)
    ));
    assert!(matches!(
        cube::parse_cube_lut("LUT_3D_SIZE 1\n0 0 0\n"),
        Err(CubeLutError::InvalidSize { .. })
    ));
    assert!(matches!(
        cube::parse_cube_lut("LUT_3D_SIZE 66\n"),
        Err(CubeLutError::InvalidSize { .. })
    ));
    assert!(matches!(
        cube::parse_cube_lut("LUT_3D_SIZE 2\nDOMAIN_MIN 0 0 0\nDOMAIN_MIN 0 0 0\n"),
        Err(CubeLutError::InvalidDomain { .. })
    ));
    assert!(matches!(
        cube::parse_cube_lut("LUT_3D_SIZE 2\nNaN 0 0\n"),
        Err(CubeLutError::InvalidEntry { .. })
    ));
    assert!(matches!(
        cube::parse_cube_lut("LUT_3D_SIZE 2\n5.0 0 0\n"),
        Err(CubeLutError::InvalidEntry { .. })
    ));
    assert!(matches!(
        cube::parse_cube_lut("LUT_3D_SIZE 2\n0 0 0\n"),
        Err(CubeLutError::CountMismatch {
            expected: 8,
            got: 1
        })
    ));
    let huge = "a".repeat(MAX_LUT_BYTES + 1);
    assert!(matches!(
        cube::parse_cube_lut(&huge),
        Err(CubeLutError::TooLarge { .. })
    ));
    let (fallback, err) = cube::load_or_identity("LUT_3D_SIZE 2\nbad");
    assert!(err.is_some());
    assert_eq!(fallback.sample([0.2, 0.5, 0.8]), [0.2, 0.5, 0.8]);
}

#[test]
fn gpu_neutral_matches_plain_and_effects_shift_pixels() {
    let Ok(s) = Screen::open(None, [64, 64], false, Method::General) else {
        return;
    };
    let mid = 64 * 32 + 32;
    let mut post = Post::new(&s.device, &s.queue, TextureFormat::Rgba8Unorm);
    let base_look = crate::post::Look {
        bloom: 0.0,
        metering: false,
        film: false,
        exposure: 0.0,
        locked: false,
        vignette: 0.0,
        camera: Default::default(),
    };
    let neutral = LookSettings::default();
    let plain = render_rgb(&mut post, &s, base_look, &neutral, [0.4, 0.25, 0.15]);
    assert!(post.look_pass.is_none());

    // 浦肯野低照度：青绿占比上升、红色相对减弱；白天几乎不变。
    let purk = LookSettings {
        purkinje: 1.0,
        ..Default::default()
    };
    let low_off = render_rgb(&mut post, &s, base_look, &neutral, [0.02, 0.01, 0.008])[mid];
    let low_on = render_rgb(&mut post, &s, base_look, &purk, [0.02, 0.01, 0.008])[mid];
    assert!(low_on[2] > low_off[2] && low_on[0] < low_off[0]);
    let day_on = render_rgb(&mut post, &s, base_look, &purk, [0.8, 0.4, 0.2])[mid];
    let day_plain = render_rgb(&mut post, &s, base_look, &neutral, [0.8, 0.4, 0.2])[mid];
    assert!(day_on[0].abs_diff(day_plain[0]) <= 2 && day_on[2].abs_diff(day_plain[2]) <= 2);

    // HDR 模式与 Look 调色会改变输出；2³ R↔B LUT 上传并生效。
    let hdr = LookSettings {
        hdr_mode: HdrMode::Hdr1000,
        ..Default::default()
    };
    let hdr_px = render_rgb(&mut post, &s, base_look, &hdr, [2.0, 2.0, 2.0])[mid];
    let sdr_px = render_rgb(&mut post, &s, base_look, &neutral, [2.0, 2.0, 2.0])[mid];
    assert_ne!(hdr_px, sdr_px);

    let swap_rb = "LUT_3D_SIZE 2\n0 0 0\n0 0 1\n0 1 0\n0 1 1\n1 0 0\n1 0 1\n1 1 0\n1 1 1\n";
    post.set_cube_lut(Some(cube::parse_cube_lut(swap_rb).unwrap()));
    let lut_on = LookSettings {
        lut_strength: 1.0,
        ..Default::default()
    };
    let swapped = render_rgb(&mut post, &s, base_look, &lut_on, [0.9, 0.1, 0.05])[mid];
    assert!(
        swapped[2] > swapped[0] + 40,
        "expected R<->B swap, got {swapped:?}"
    );

    // 雾化泛光在 bloom == 0 时仍会跑上采样并提亮高光场景。
    let fog_on = LookSettings {
        bloomy_fog: 0.8,
        ..Default::default()
    };
    let no_fog_px = render_rgb(&mut post, &s, base_look, &neutral, [3.0, 3.0, 3.0])[mid];
    post.set_extra_glow(true);
    let fog_px = render_rgb(&mut post, &s, base_look, &fog_on, [3.0, 3.0, 3.0])[mid];
    post.set_extra_glow(false);
    assert!(
        fog_px[0] > no_fog_px[0],
        "expected bloomy fog to brighten bright scene: fog={fog_px:?}, base={no_fog_px:?}"
    );

    // 切回中性后释放 LookPass 并与最初结果逐像素一致。
    post.set_cube_lut(None);
    let after = render_rgb(&mut post, &s, base_look, &neutral, [0.4, 0.25, 0.15]);
    assert!(post.look_pass.is_none());
    assert_eq!(plain, after);
}
