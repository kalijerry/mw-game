//! 复古摄像机在奇数宽高下的换档、历史与界面合成。无离屏设备时跳过。
use glam::Vec3;
use mw_graphics::lens::TapeSettings;
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    textures::TileSet,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;

const SIZE: [u32; 2] = [163, 121];

fn shot(r: &mut Renderer, name: &str) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!("mw-tape-{}-{name}.png", std::process::id()));
    r.time_of_day = 0.42;
    let frame = Frame {
        eye: Vec3::new(8., 4., -3.).into(),
        forward: Vec3::new(0., -0.2, 1.).normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 80.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        let patch = egui::Rect::from_min_max(egui::pos2(12., 12.), egui::pos2(60., 42.));
        ui.painter()
            .rect_filled(patch, 0., egui::Color32::from_rgb(31, 83, 193));
    });
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut picture = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut picture).expect("截图");
    let _ = std::fs::remove_file(path);
    picture
}

fn pixel(picture: &[u8], (x, y): (usize, usize)) -> [u8; 4] {
    let at = (y * SIZE[0] as usize + x) * 4;
    picture[at..at + 4].try_into().expect("RGBA")
}

#[test]
fn only_the_scene_is_processed_and_switching_off_restores_it() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    r.enable_voxels(
        &TileSet::placeholder(4),
        &ShaderPack::builtin_for(Tier::Baseline),
    )
    .unwrap();
    let off = shot(&mut r, "before");
    let noise = TapeSettings {
        dark: 80,
        shot: 85,
        ..Default::default()
    };
    r.set_tape(noise);
    let on = shot(&mut r, "on");
    assert!(on.iter().zip(&off).filter(|(a, b)| a != b).count() > 1000);
    let temporal = TapeSettings {
        smear: 50,
        interlace: 80,
        chroma: 2,
        ..noise
    };
    r.set_tape(temporal);
    let start = shot(&mut r, "start");
    let next = shot(&mut r, "next");
    assert!(start != next);
    for y in 16..38 {
        for x in 16..56 {
            let base = pixel(&off, (x, y));
            assert!(base[0] < 45 && base[1] < 95 && base[2] > 180);
            assert_eq!(pixel(&on, (x, y)), base);
            assert_eq!(pixel(&next, (x, y)), base);
        }
    }
    r.set_tape(Default::default());
    assert!(off == shot(&mut r, "after"));
    r.set_tape(temporal);
    assert!(start == shot(&mut r, "restart"));
}
