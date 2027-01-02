//! 复用实际片元程序检查贴图、亚像素混合和树木开关。
use super::*;
use mw_horizon::{SurfaceAtlas, SurfacePatch};
use std::sync::Arc;

type Coord = i64;

#[test]
fn surface_uses_real_layers_then_returns_to_filtered_ground() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_low())
        .unwrap();
    r.time_of_day = 0.5;
    let (v, device) = r.voxels().unwrap();
    v.fog = [3000., 4000.];
    v.upload(device, &[patch()]);
    let feed = Feed::default();
    let own = feed.clone();
    r.set_scene_effect(ID, |dev| Box::new(Horizon::new(dev, own)))
        .unwrap();
    let blocks = vec![("top".into(), [2, 2, 1, 2, 2, 2])];
    let tiles = vec![
        vec![],
        [0, 210, 0, 255].repeat(4),
        [0, 0, 220, 255].repeat(4),
    ];
    let atlas = SurfaceAtlas::new(&blocks, 2, &tiles);
    let mut precise = SurfacePatch::new([-254, -254], None);
    for x in -8..=8 {
        for z in -8..=8 {
            precise.ground([x, z], Some(64), atlas.layers("top"), [0; 2]);
            precise.tree([x, z], 69, 70, Some([0, 0, 230]));
        }
    }
    precise.finish();
    {
        let mut input = feed.borrow_mut();
        input.field = Some(field());
        input.materials = Some(Arc::new(atlas));
        input.surface = Some(precise);
        input.fog = [3000., 4000.];
        input.controls = Some([0., 1., 0., 0.]);
    }
    let mut view = |height| hue(center(&mut r, height, Vec3::new(0.5, GROUND, 0.5)));
    // 一个像素从不足一个纹素到覆盖多个方块，图集退回高度场红色。
    for height in [GROUND + 2., GROUND + 30., GROUND + 80.] {
        assert_eq!(view(height), 1, "顶面贴图，高度 {height}");
    }
    assert_eq!(view(GROUND + 480.), 0);
    // 改到零半径时已上传的贴图也应消失，恢复设置无需再次上传。
    feed.borrow_mut().range = Some([0., 4096., 0.]);
    assert_eq!(view(GROUND + 30.), 0);
    feed.borrow_mut().range = Some([512., 4096., 0.]);
    assert_eq!(view(GROUND + 30.), 1);
    feed.borrow_mut().controls = Some([0., 0., 0., 0.]);
    assert_eq!(view(GROUND + 30.), 0);
    feed.borrow_mut().controls = Some([0., 1., 50., 0.]);
    assert_eq!(view(GROUND + 30.), 2);
}

#[test]
fn sampling_needs_a_nonzero_radius_and_a_visible_surface_layer() {
    let mut inbox = mw_horizon::Inbox {
        controls: Some([0., 0., 0., 1.]),
        ..Default::default()
    };
    assert!(!inbox.surface_enabled());
    inbox.range = Some([32., 4096., 1.]);
    assert!(inbox.surface_enabled());
    inbox.range = Some([0., 4096., 1.]);
    assert!(!inbox.surface_enabled());
    inbox.controls = Some([0., 1., 120., 1.]);
    assert!(!inbox.surface_enabled());
    inbox.range = None;
    assert!(inbox.surface_enabled());
}

#[test]
fn layer_overflow_bad_sizes_and_missing_textures_fall_back() {
    let mut blocks: Vec<_> = (1..=256).map(|i| (format!("tile{i}"), [i; 6])).collect();
    blocks.push(("base:grass".into(), [256; 6]));
    blocks.push(("missing".into(), [0; 6]));
    let tiles = vec![vec![31, 107, 203, 255]; 257];
    let atlas = SurfaceAtlas::new(&blocks, 1, &tiles);
    assert_eq!(atlas.layers("base:grass"), [1; 2]);
    assert_eq!(atlas.layers("tile256"), [1; 2]);
    assert_eq!(atlas.layers("tile255"), [0; 2]);
    assert_eq!(atlas.layers("missing"), [0; 2]);
    for size in [0, 2, u32::MAX] {
        assert_eq!(
            SurfaceAtlas::new(&blocks, size, &tiles).layers("base:grass"),
            [0; 2]
        );
    }
}

#[test]
fn window_slides_without_rounding_world_coordinates() {
    let v: Coord = 1 << 47;
    let mut old = SurfacePatch::new([v, -v], None);
    let shared = [v + 90, -v + 35];
    old.ground(shared, Some(32600), [1, 2], [4, 12]);
    old.tree(shared, 32601, 32617, None);
    old.tree(shared, 32614, 32623, Some([0, 200, 0]));
    old.ground([v, -v], None, [0; 2], [0; 2]);
    old.finish();
    let next = SurfacePatch::new([v + 64, -v - 64], Some(&old));
    assert!(next.filled(shared));
    assert!(!next.filled([v, -v]));
    assert!(old.filled([v, -v]));
    assert!(!SurfacePatch::new([-v, v], Some(&old)).filled(shared));
}
