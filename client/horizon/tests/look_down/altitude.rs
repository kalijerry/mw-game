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
        let ground = Vec3::new(-35_000., GROUND, -18_000.);
        let sky = center(&mut r, h, up);
        let blank = center(&mut r, h, ground);
        let mut links = [1; 20];
        links[5] |= 16 << 16;
        links[19] = 0;
        feed.borrow_mut().aerial = Some(update(&links, &[(0, [18, 200, 15, 0])]));
        let pixel = center(&mut r, h, ground);
        assert_eq!(hue(pixel), 1, "缺子页时看父页 {pixel:?}");
        assert_eq!(sky, center(&mut r, h, up));
        links[19] = 3584;
        feed.borrow_mut().aerial = Some(update(&links, &[(3583, [210, 23, 10, 33])]));
        let pixel = center(&mut r, h, ground);
        assert_eq!(hue(pixel), 0, "西北根的东南子页 {pixel:?}");
        assert_eq!(hue(center(&mut r, h, -ground)), 1);
        feed.borrow_mut().aerial = Some(update(&[], &[]));
        assert_eq!(blank, center(&mut r, h, ground));
        feed.borrow_mut().field = Some(field());
        feed.borrow_mut().floor = Some(190.);
        let low = center(&mut r, 300., Vec3::new(0., GROUND, 0.));
        feed.borrow_mut().aerial = Some(update(&links, &[(0, [1, 1, 255, 0])]));
        assert_eq!(low, center(&mut r, 300., Vec3::new(0., GROUND, 0.)));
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
