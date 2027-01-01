//! 第一人称的手在墙前自己做深度测试。单采样档换手持物、调整窗口、切回普通档都不能留旧图。
use glam::{Mat3, Vec3};
use mw_graphics::viewmodel::{HandFrame, HandLight, HandVertex};
use mw_graphics::voxel::{compose::Image, pack::ShaderPack, textures::TileSet};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::ChunkMesh;

/// 蓝墙紧贴镜头，比两片手部模型都近。
fn wall() -> ChunkMesh {
    let mut mesh = ChunkMesh::default();
    for (x, y) in [(7., 7.), (9., 7.), (9., 9.), (7., 9.)] {
        mesh.opaque.vertices.push(ChunkVertex {
            pos: [x, y, 7.875],
            normal: 4,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 255,
            sky_light: 0,
            ao: 0,
            flags: 0,
        });
    }
    mesh.opaque.indices = vec![0, 1, 2, 0, 2, 3];
    mesh
}

fn hand_with_triangles(r: &mut Renderer, key: u64, color: [u8; 4], with_backing: bool) {
    // 先画近处的三角形。开启背板时，投影重合的绿色背板在 color 不透明时不能盖住它。
    let mut vertices = Vec::new();
    let layers: &[_] = if with_backing {
        &[(1., 0), (2., 1)]
    } else {
        &[(1., 0)]
    };
    for &(z, image) in layers {
        for (x, y) in [(-0.5, -0.4), (0.5, -0.4), (0., 0.5)] {
            vertices.push(HandVertex {
                pos: [x * z, y * z, -z],
                normal: [0., 0., 1.],
                uv: [0.5; 2],
                image,
            });
        }
    }
    let images = [color, [0, 255, 0, 255]].map(|c| Image::new(1, 1, c.to_vec()).unwrap());
    r.set_hand(Some(HandFrame {
        vertices: &vertices,
        key,
        images: &images,
        view_to_world: Mat3::IDENTITY,
        light: HandLight {
            block: 1.,
            ..Default::default()
        },
    }));
}

fn hand(r: &mut Renderer, key: u64, color: [u8; 4]) {
    hand_with_triangles(r, key, color, true);
}

fn pixels(r: &mut Renderer) -> (usize, usize, Vec<u8>) {
    // 同一进程中几组离屏测试并行拍照，避免读到另一只手或被抢先删图。
    let path = std::env::temp_dir().join(format!(
        "mw-hand-{}-{:?}.png",
        std::process::id(),
        std::thread::current().id()
    ));
    let frame = Frame {
        eye: Vec3::splat(8.).into(),
        forward: -Vec3::Z,
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).unwrap();
    let _ = std::fs::remove_file(path);
    (info.width as usize, info.height as usize, data)
}

/// 返回中心、左上角和红色边缘有没有部分覆盖的像素。
fn shot(r: &mut Renderer) -> ([u8; 3], [u8; 3], bool) {
    let (w, h, data) = pixels(r);
    let at = (w * (h / 2) + w / 2) * 4;
    let center = [data[at], data[at + 1], data[at + 2]];
    let corner = [data[0], data[1], data[2]];
    let edge = data.chunks_exact(4).any(|p| p[0] > 0 && p[0] < center[0]);
    (center, corner, edge)
}

#[test]
fn single_sample_hand_preserves_the_scene_and_has_its_own_depth() {
    let Ok(mut r) = Renderer::offscreen([128, 96], false) else {
        return;
    };
    let mut tiles = TileSet::placeholder(2);
    for p in tiles.layers[1].chunks_exact_mut(4) {
        p.copy_from_slice(&[0, 0, 255, 255]);
    }
    let basic = ShaderPack::builtin();
    let fast = ShaderPack::fast_raster();
    let regular_samples = r.samples();
    r.enable_voxels(&tiles, &fast).unwrap();
    assert!(!r.needs_unseen());
    r.set_monitors(vec![mw_scene::voxel::monitor::Monitor {
        cell: [1, 1, 1],
        face: 0,
        tile: [0, 0, 1, 1],
        camera: [3, 2, 1],
        look: 0,
        range: 16,
        live: true,
    }]);
    assert!(r.needs_unseen());
    r.set_monitors(Vec::new());
    assert!(!r.needs_unseen());
    let (v, device) = r.voxels().unwrap();
    v.upload(device, &[wall()]);
    let (wall, corner, _) = shot(&mut r);
    assert!(wall[2] > 80 && wall[0] == 0 && corner == wall);

    let red = [255, 0, 0, 255];
    hand(&mut r, 1, red);
    let (front, outside, blended) = shot(&mut r);
    assert_eq!(r.samples(), 1);
    assert_eq!(outside, wall);
    assert!(front[0] > 80 && front[1] == 0 && front[2] == 0);
    assert!(!blended, "单采样边缘不应混入背景");
    hand(&mut r, 2, [255, 255, 0, 255]);
    let (changed, _, _) = shot(&mut r);
    assert!(changed[0] > 80 && changed[1] > 80);
    r.resize([160, 96]);
    hand(&mut r, 1, red);
    assert_eq!(shot(&mut r), (front, wall, false));

    r.set_shader_pack(&basic).unwrap();
    assert_eq!(r.samples(), regular_samples);
    assert!(r.needs_unseen());
    hand(&mut r, 1, red);
    assert_eq!(shot(&mut r), (front, wall, true));
    r.set_shader_pack(&fast).unwrap();
    assert_eq!(r.samples(), 1);
    hand(&mut r, 1, red);
    assert_eq!(shot(&mut r), (front, wall, false));
    r.set_hand(None);
    assert_eq!(shot(&mut r).0, wall);

    let mut broken = fast;
    broken.source = "无效着色器".into();
    r.enable_voxels(&tiles, &broken).unwrap();
    let (v, _) = r.voxels().unwrap();
    // 两种包同属基础档，实机报告要能区分退回后的普通管线。
    assert_eq!(v.tier(), basic.tier);
    assert!(v.fallback().is_some() && !v.fast_raster());
    assert_eq!(r.samples(), regular_samples);
    assert!(r.needs_unseen());
}

#[test]
fn transparent_and_translucent_hand_blend_with_the_scene() {
    let Ok(mut r) = Renderer::offscreen([128, 96], false) else {
        return;
    };
    let mut tiles = TileSet::placeholder(2);
    for p in tiles.layers[1].chunks_exact_mut(4) {
        p.copy_from_slice(&[0, 0, 255, 255]);
    }
    let basic = ShaderPack::builtin();
    let fast = ShaderPack::fast_raster();
    r.enable_voxels(&tiles, &fast).unwrap();
    let (v, device) = r.voxels().unwrap();
    v.upload(device, &[wall()]);
    let (wall_rgb, _, _) = shot(&mut r);
    assert!(wall_rgb[2] > 80 && wall_rgb[0] == 0);

    for (name, pack) in [("direct", &fast), ("layered", &basic)] {
        r.set_shader_pack(pack).unwrap();
        // 全透明黑色像素（如 glass.png 中心）在无背板时应完全透出背景蓝墙，不能变成纯黑。
        hand_with_triangles(&mut r, 10, [0, 0, 0, 0], false);
        let (clear, _, _) = shot(&mut r);
        assert_eq!(clear, wall_rgb, "{name}: 全透明手持像素不应盖成黑块");

        // 半透明红色在无背板时应与背景蓝墙混合，同时保留背景蓝色分量。
        hand_with_triangles(&mut r, 11, [255, 0, 0, 128], false);
        let (tinted, _, _) = shot(&mut r);
        assert!(
            tinted[0] > 40 && tinted[2] > 40 && tinted[2] < wall_rgb[2],
            "{name}: 半透明手持像素应与背景混合：wall={wall_rgb:?} tinted={tinted:?}"
        );

        // 有不透明绿背板时，全透明前景应透出绿背板，半透明红前景应与绿背板混合。
        hand_with_triangles(&mut r, 12, [0, 0, 0, 0], true);
        let (behind, _, _) = shot(&mut r);
        assert!(
            behind[1] > 80 && behind[0] == 0 && behind[2] == 0,
            "{name}: 全透明前景应透出绿色背板：{behind:?}"
        );
        hand_with_triangles(&mut r, 13, [255, 0, 0, 128], true);
        let (over_arm, _, _) = shot(&mut r);
        assert!(
            over_arm[0] > 40 && over_arm[1] > 40 && over_arm[1] < behind[1] && over_arm[2] == 0,
            "{name}: 半透明前景应与绿色背板混合：behind={behind:?} over_arm={over_arm:?}"
        );
    }
}

#[test]
fn photo_blur_preserves_the_hand_silhouette() {
    let Ok(mut r) = Renderer::offscreen([128, 96], false) else {
        return;
    };
    let pack = ShaderPack::builtin_high();
    let tiles = TileSet::placeholder(2);
    r.enable_voxels(&tiles, &pack).unwrap();
    let (v, device) = r.voxels().unwrap();
    assert_eq!(v.tier(), pack.tier);
    v.upload(device, &[wall()]);
    hand(&mut r, 17, [255, 0, 0, 255]);
    let silhouette = |r: &mut Renderer| {
        pixels(r)
            .2
            .chunks_exact(4)
            .map(|p| p[0] > 80 && p[1] == 0 && p[2] == 0)
            .collect::<Vec<_>>()
    };
    let before = silhouette(&mut r);
    assert!(before.iter().any(|&red| red) && before.iter().any(|&red| !red));
    let mut lens = r.lens_settings();
    lens.basic.depth_of_field = mw_graphics::DepthBlur::Photo;
    lens.basic.focus_distance = Some(5.);
    lens.basic.blur_amount = 4.;
    lens.optical.enabled = true;
    lens.optical.preset_id = 3;
    lens.bokeh.axial = 1.;
    r.set_lens_settings(lens);
    let after = silhouette(&mut r);
    let changed = before.iter().zip(after).filter(|(a, b)| **a != *b).count();
    assert_eq!(changed, 0, "景深不能改变手持物的轮廓");
}
