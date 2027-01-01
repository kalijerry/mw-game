//! 树节点有缺页时，远处的高空地面仍由父页覆盖，增量上传不改变别的槽。
use super::*;
use mw_horizon::Aerial;

fn update(links: &[u32], changed: &[(u32, [u8; 4])]) -> Aerial {
    Aerial {
        origin: [-(1 << 26); 2],
        links: links.to_vec(),
        tiles: changed
            .iter()
            .map(|&(slot, c)| (slot, vec![c; 34 * 34]))
            .collect(),
    }
}

#[test]
fn page_tree_covers_the_ground_and_leaves_sky_clear() {
    for pack in [ShaderPack::builtin_low(), ShaderPack::builtin_top()] {
        let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
            return;
        };
        r.enable_voxels(&TileSet::placeholder(4), &pack).unwrap();
        r.time_of_day = 0.5;
        let (v, device) = r.voxels().unwrap();
        assert_eq!(v.tier(), pack.tier);
        v.fog = [150., 3350.];
        v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
            .into_iter()
            .fold(Effects::ALL, Effects::without);
        v.upload(device, &[patch()]);
        let feed = Feed::default();
        let own = feed.clone();
        r.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
            .unwrap();
        feed.borrow_mut().fog = [150., 3350.];
        feed.borrow_mut().sea = GROUND;
        feed.borrow_mut().near = 176.;
        let h = 100_000.;
        let up = Vec3::new(1000., 200_000., 0.);
        let ground = Vec3::new(-15_000., GROUND, -18_000.);
        let sky = center(&mut r, h, up);
        let blank = center(&mut r, h, ground);
        // 从西北根连续取十次东南子页，最细一级宽 32768 格，落点在页内。
        let mut links = [1; 56];
        let mut node = 5;
        for first in (16..56).step_by(4) {
            links[node] |= (first as u32) << 16;
            node = first + 3;
        }
        links[node] = 0;
        feed.borrow_mut().aerial = Some(update(&links, &[(0, [18, 200, 15, 0])]));
        let pixel = center(&mut r, h, ground);
        assert_eq!(hue(pixel), 1, "缺子页时看父页 {pixel:?}");
        assert_eq!(sky, center(&mut r, h, up));
        links[node] = 3584;
        feed.borrow_mut().aerial = Some(update(&links, &[(3583, [210, 23, 10, 33])]));
        let pixel = center(&mut r, h, ground);
        assert_eq!(hue(pixel), 0, "西北根的东南子页 {pixel:?}");
        let edge = Vec3::new(-1000., GROUND, -18_000.);
        assert_eq!(hue(center(&mut r, h, edge)), 1, "粗细页接缝处回到共同父层");
        assert_eq!(hue(center(&mut r, h, -ground)), 1);
        feed.borrow_mut().aerial = Some(update(&[], &[]));
        assert_eq!(blank, center(&mut r, h, ground));
        feed.borrow_mut().field = Some(field());
        feed.borrow_mut().floor = Some(190.);
        let low = center(&mut r, 300., Vec3::new(0., GROUND, 0.));
        feed.borrow_mut().aerial = Some(update(&links, &[(0, [1, 1, 255, 0])]));
        assert_eq!(low, center(&mut r, 300., Vec3::new(0., GROUND, 0.)));
        // 低层雾程到 3350 格结束，高空图层到 4096 才开始。中间仍要看见红色地面。
        for height in [2048., 3350., 4096., 4160.] {
            let p = center(&mut r, height, Vec3::new(0., GROUND, 0.));
            assert_eq!(hue(p), 0, "下降到 {height} 时被雾吞掉了 {p:?}");
        }
    }
}

#[test]
fn all_altitude_programs_are_valid() {
    for samples in [1, 4] {
        for early in [false, true] {
            let source = mw_horizon::source(samples, early);
            mw_graphics::shader_check::validate(&source).unwrap();
        }
    }
}

// 用实际片元程序量取落点。相机高十万格，平地落点距镜头约 111800 格。
// 将同一条射线与正、负半径三十万的曲面相交，水平距离约 158000 和 95000 格。
#[test]
fn signed_curvature_projects_both_sides_of_the_flat_surface() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_low())
        .unwrap();
    r.time_of_day = 0.5;
    let (v, device) = r.voxels().unwrap();
    v.fog = [3000., 4000.];
    v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
        .into_iter()
        .fold(Effects::ALL, Effects::without);
    v.upload(device, &[patch()]);
    let feed = Feed::default();
    let own = feed.clone();
    r.set_scene_effect(ID, |dev| Box::new(Horizon::new(dev, own)))
        .unwrap();
    let height = GROUND + 100_000.;
    let target = Vec3::new(-50_000., GROUND, -100_000.);
    let sky = center(&mut r, height, target);
    {
        let mut inbox = feed.borrow_mut();
        inbox.fog = [3000., 4000.];
        inbox.sea = GROUND;
        inbox.near = 176.;
        inbox.aerial = Some(update(&[1; 16], &[(0, [18, 200, 15, 0])]));
    }
    let mut view = |k, limit| {
        feed.borrow_mut().controls = Some([k, 0., 1e8, 1.]);
        feed.borrow_mut().range = Some([2048., limit, 0.]);
        center(&mut r, height, target)
    };
    let curvature = 1. / 300_000.;
    assert_eq!(view(0., 103_000.), sky);
    assert_eq!(hue(view(-curvature, 103_000.)), 1);
    assert_eq!(hue(view(0., 126_000.)), 1);
    assert_eq!(view(curvature, 126_000.), sky);
    assert_eq!(hue(view(curvature, 180_000.)), 1);
}
