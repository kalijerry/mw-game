//! 物理相机（M/P/A/S、测光模式、直方图测光、ND/C-PL 滤镜及眩光隔离）在 GPU 后处理上的验证。

use super::*;
use crate::camera_opt::{CameraExposure, ExposureMode};

fn read_exposure(b: &mut Bench) -> f32 {
    let device = &b.s.device;
    let buf = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 16,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        b.post.exposure().as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buf,
            layout: TexelCopyBufferLayout::default(),
        },
        b.post.exposure().size(),
    );
    b.s.queue.submit([enc.finish()]);
    buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buf.slice(..).get_mapped_range();
    let bits = u16::from_le_bytes([bytes[0], bytes[1]]);
    let exp = ((bits >> 10) & 0x1f) as i32;
    let mant = (bits & 0x3ff) as u32;
    if exp == 0 {
        0.0
    } else {
        let f = 1.0 + mant as f32 / 1024.0;
        f * 2.0f32.powi(exp - 15)
    }
}

#[test]
fn m_p_a_s_modes_match_brightness_on_gpu() {
    let Some(mut b) = Bench::new() else { return };
    let base = Look {
        metering: true,
        film: true,
        ..PLAIN
    };
    let cam = |mode, aperture, shutter, auto_iso| Look {
        camera: CameraExposure {
            mode,
            aperture,
            shutter,
            auto_iso,
            ..Default::default()
        },
        ..base
    };
    let modes = [
        ("P", cam(ExposureMode::Program, 4.0, 1.0 / 125.0, false)),
        ("A", cam(ExposureMode::Aperture, 5.6, 1.0 / 125.0, true)),
        ("S", cam(ExposureMode::Shutter, 4.0, 1.0 / 250.0, true)),
        (
            "M+AutoISO",
            cam(ExposureMode::Manual, 4.0, 1.0 / 125.0, true),
        ),
    ];
    let mut vals = Vec::new();
    for (label, look) in modes {
        b.post.reset();
        let got = middle(&b.run(look, 16., |_, _| 0.36));
        vals.push((label, got));
    }
    let ref_val = vals[0].1;
    for (label, got) in &vals {
        assert!(
            got.abs_diff(ref_val) <= 2,
            "{label}: {got} vs ref {ref_val} ({vals:?})"
        );
    }
    // 0.18 经 film_curve 映射约 109。
    assert!((105..=114).contains(&ref_val), "{vals:?}");
}

#[test]
fn histogram_metering_resists_sun_and_black_walls_on_gpu() {
    let Some(mut b) = Bench::new() else { return };
    let meter_look = |histogram| Look {
        metering: true,
        film: true,
        camera: CameraExposure {
            mode: ExposureMode::Program,
            meter: crate::camera_opt::MeterMode::Average,
            histogram,
            ..Default::default()
        },
        ..PLAIN
    };
    let hist = meter_look(true);
    let plain = meter_look(false);
    b.post.reset();
    let clean = middle(&b.run(hist, 16., |_, _| 0.36));
    b.post.reset();
    let with_sun = middle(&b.run(
        hist,
        16.,
        |x, y| if x < 14 && y < 14 { 500.0 } else { 0.36 },
    ));
    let wall_scene = |x, _| if x < 38 { 0.0005 } else { 0.36 };
    b.post.reset();
    let with_wall = b.run(hist, 16., wall_scene)[(SIZE[1] / 2 * SIZE[0] + 50) as usize];
    b.post.reset();
    let plain_wall = b.run(plain, 16., wall_scene)[(SIZE[1] / 2 * SIZE[0] + 50) as usize];
    assert!(
        with_sun.abs_diff(clean) <= 10,
        "sun={with_sun} clean={clean}"
    );
    assert!(
        with_wall.abs_diff(clean) <= 28 && with_wall + 25 < plain_wall,
        "wall={with_wall} plain_wall={plain_wall} clean={clean}"
    );
}

#[test]
fn nd_and_cpl_attenuate_manual_exposure_on_gpu() {
    let Some(mut b) = Bench::new() else { return };
    let manual = |nd_stops, cpl_enabled| Look {
        metering: true,
        film: true,
        camera: CameraExposure {
            mode: ExposureMode::Manual,
            aperture: 4.0,
            shutter: 1.0 / 125.0,
            iso: 100.0,
            nd_stops,
            cpl_enabled,
            ..Default::default()
        },
        ..PLAIN
    };
    b.post.reset();
    let base = middle(&b.run(manual(0, false), 16., |_, _| 0.36));
    b.post.reset();
    let nd2 = middle(&b.run(manual(2, false), 16., |_, _| 0.36));
    b.post.reset();
    let cpl = middle(&b.run(manual(0, true), 16., |_, _| 0.36));
    assert!(nd2 + 25 < base, "nd2={nd2} base={base}");
    assert!(cpl + 15 < base, "cpl={cpl} base={base}");
}

#[test]
fn additive_glare_does_not_feedback_into_metering() {
    let Some(mut b) = Bench::new() else { return };
    let (device, queue) = (&b.s.device, &b.s.queue);
    let make = |format, usage| {
        targets::texture(device, "test", SIZE, Output { format, samples: 1 }, usage)
    };
    let from = make(
        TextureFormat::Rgba16Float,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let glare = make(
        TextureFormat::Rgba16Float,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let to = make(TextureFormat::Rgba8Unorm, TextureUsages::COPY_SRC);
    let fill_tex = |tex: &Texture, v: f32| {
        let h = half(v);
        let data: Vec<u16> = vec![[h, h, h, half(1.)]; (SIZE[0] * SIZE[1]) as usize]
            .into_iter()
            .flatten()
            .collect();
        queue.write_texture(
            tex.as_image_copy(),
            bytemuck::cast_slice(&data),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE[0] * 8),
                rows_per_image: None,
            },
            tex.size(),
        );
    };
    fill_tex(&from, 0.36);
    fill_tex(&glare, 25.0);
    let look = Look {
        metering: true,
        film: true,
        camera: CameraExposure {
            mode: ExposureMode::Program,
            histogram: true,
            ..Default::default()
        },
        ..PLAIN
    };
    let views = [
        from.create_view(&Default::default()),
        glare.create_view(&Default::default()),
        to.create_view(&Default::default()),
    ];
    let run_once = |b: &mut Bench, light: Option<&TextureView>| {
        b.post.reset();
        let mut enc = b.s.device.create_command_encoder(&Default::default());
        b.post.meter(
            &b.s.device,
            &b.s.queue,
            &mut enc,
            &views[0],
            SIZE,
            look,
            16.,
        );
        b.post
            .compose(&b.s.device, &mut enc, (&views[0], &views[2]), light);
        b.s.queue.submit([enc.finish()]);
        read_exposure(b)
    };
    let plain_exp = run_once(&mut b, None);
    let glare_exp = run_once(&mut b, Some(&views[1]));
    assert!(
        (plain_exp - glare_exp).abs() < 1e-4,
        "{plain_exp} {glare_exp}"
    );
}
