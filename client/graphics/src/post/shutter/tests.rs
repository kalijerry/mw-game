use super::*;
use glam::{DVec3, Vec3};

fn shot() -> Shot {
    Shot {
        camera: Lens {
            eye: DVec3::ZERO,
            forward: Vec3::NEG_Z,
            up: Vec3::Y,
            fovy: 1.,
            aspect: 1.,
            far: 100.,
            seconds: 0.,
        },
        settings: LensSettings::default(),
        quality: Quality::default(),
        request: None,
        upscaled: false,
        size: [64, 64],
    }
}

#[test]
fn final_frame_is_truncated_and_the_result_holds() {
    let mut exposure = Integration::default();
    assert_eq!(exposure.weight(shot(), 0.25, 1.), 1.);
    assert_eq!(exposure.weight(shot(), 0.5, 1.), 2. / 3.);
    assert_eq!(exposure.weight(shot(), 0.5, 1.), 0.25);
    assert_eq!(exposure.weight(shot(), 0.25, 1.), 0.);
}

#[test]
fn moving_the_tripod_or_changing_the_scene_restarts_the_exposure() {
    let mut exposure = Integration::default();
    let mut shot = shot();
    exposure.dimension("a");
    assert_eq!(exposure.weight(shot, 0.1, 1.), 1.);
    exposure.dimension("a");
    assert_eq!(exposure.weight(shot, 0.1, 1.), 0.5);
    exposure.dimension("b");
    assert_eq!(exposure.weight(shot, 0.1, 1.), 1.);
    shot.camera.eye.x += 0.0001;
    assert_eq!(exposure.weight(shot, 0.1, 1.), 1.);
    shot.camera.forward.x += 0.001;
    assert_eq!(exposure.weight(shot, 0.1, 1.), 1.);
    shot.quality.temporal = !shot.quality.temporal;
    assert_eq!(exposure.weight(shot, 0.1, 1.), 1.);
    shot.size[0] *= 2;
    assert_eq!(exposure.weight(shot, 0.1, 1.), 1.);
    exposure.reset();
    assert_eq!(exposure.weight(shot, 0.1, 1.), 1.);
}

/// 直接读回线性半精度值。两帧都大于显示白，若先做色调映射，结果就不会是 (2, 0, 3)。
#[test]
fn hdr_exposure_uses_time_instead_of_frame_count() {
    use crate::device::Screen;
    use crate::upscale::Method;
    use wgpu::util::{DeviceExt, TextureDataOrder};
    use wgpu::*;

    let Ok(screen) = Screen::open(None, [64, 64], false, Method::General) else {
        return;
    };
    let (d, q) = (&screen.device, &screen.queue);
    let pixel = |rgb: [u16; 4]| {
        d.create_texture_with_data(
            q,
            &TextureDescriptor {
                label: None,
                size: Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba16Float,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&rgb),
        )
        .create_view(&Default::default())
    };
    let red = pixel([0x4800, 0, 0, 0x3c00]);
    let blue = pixel([0, 0, 0x4400, 0x3c00]);
    let mut exposure = Integration::default();
    let mut state = shot();
    state.settings.shutter = Shutter::Long;
    state.settings.basic.camera.shutter = 1.;
    let mut frame = |color: &TextureView, delta_ms| {
        let mut encoder = d.create_command_encoder(&Default::default());
        let input = Input {
            lens: &state.camera,
            settings: state.settings,
            quality: state.quality,
            request: None,
            delta_ms,
            color,
            motion: None,
            depth: None,
        };
        let out = exposure.draw(d, q, &mut encoder, input).unwrap();
        q.submit([encoder.finish()]);
        out
    };
    frame(&red, 250.);
    frame(&blue, 800.);
    let out = frame(&red, 100.);
    let buf = d.create_buffer(&BufferDescriptor {
        label: None,
        size: 8,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = d.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        out.texture().as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buf,
            layout: Default::default(),
        },
        Extent3d::default(),
    );
    q.submit([encoder.finish()]);
    buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buf.slice(..).get_mapped_range();
    assert_eq!(
        bytemuck::cast_slice::<_, u16>(&bytes)[..3],
        [0x4000, 0, 0x4200]
    );
}
