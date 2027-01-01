//! `mw-map` 跨模块接线集成测试：编解码往返、坏数据拒收、顺序确定性与 64 位远坐标边界。

use mw_coord::{coord, delta, Coord};
use mw_map::{
    clock_phase, color_of, composite_mosaic, decode_map_id, decode_pos, encode_map_id, encode_pos,
    needle_angle_rad, parse_coords, pick_badge_at, pick_marker_at, project_to_viewport,
    query_badges_in_bounds, query_markers_in_bounds, region_of, render, Column, FrameEntry,
    MapBounds, MapCache, MapSheet, MapSheetStore, MarkerBadge, MarkerKind, MarkerStatus,
    OverlayMarker, Region, Viewport, WallFrameStore, REGION, SHEET_SIZE,
};
use std::f32::consts::{FRAC_PI_2, PI};

fn far_sheet(id: u64, x: Coord, z: Coord) -> MapSheet {
    let mut s = MapSheet::new(id, "base:overworld", x, z, 1);
    let last = SHEET_SIZE - 1;
    s.set_pixel(0, 0, [255, 10, 20, 255]);
    s.set_pixel(last, 0, [10, 255, 30, 255]);
    s.set_pixel(0, last, [20, 30, 255, 255]);
    s.set_pixel(last, last, [240, 220, 40, 255]);
    s
}

#[test]
fn sheet_codec_round_trips_banners_and_rejects_corrupt_bytes() {
    let (fx, fz): (Coord, Coord) = (1_500_000_000_123, -2_500_000_000_456);
    let mut sheet = far_sheet(7, fx, fz);
    let v0 = sheet.version;
    assert!(sheet.toggle_banner(fx, fz, [200, 40, 40], "北哨站".into()));
    assert!(sheet.toggle_banner(fx + 8, fz - 8, [40, 180, 90], String::new()));
    assert!(!sheet.toggle_banner(fx + 8, fz - 8, [40, 180, 90], String::new()));
    assert_eq!((sheet.banners.len(), sheet.version), (1, v0 + 3));
    assert!(sheet.world_to_pixel(fx, fz).is_some());
    assert!(sheet.world_to_pixel(fx + 10_000, fz).is_none());

    let encoded = sheet.encode();
    assert_eq!(encoded, sheet.encode(), "编码输出须确定性一致");
    let (decoded, used) = MapSheet::decode(&encoded).expect("合法地图画应能解码");
    assert_eq!((used, decoded), (encoded.len(), sheet));

    // 坏魔数、错版本、截断头、超上限旗帜数、零长度 RLE 与非法 UTF-8 均应拒收。
    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    let mut bad_ver = encoded.clone();
    bad_ver[4] = 99;
    let dim_start = 4 + 1 + 8 + 1 + 1 + 8 + 8 + 8 + 2;
    let banner_off = dim_start + "base:overworld".len();
    let mut bad_banners = encoded.clone();
    bad_banners[banner_off..banner_off + 4].copy_from_slice(&4097u32.to_le_bytes());
    let mut zero_run = encoded.clone();
    let rle_off = encoded.len() - 6;
    zero_run[rle_off..rle_off + 2].copy_from_slice(&0u16.to_le_bytes());
    let mut bad_utf8 = encoded.clone();
    bad_utf8[dim_start] = 0xFF;
    for bad in [
        &bad_magic[..],
        &bad_ver,
        &encoded[..20],
        &bad_banners,
        &zero_run,
        &bad_utf8,
    ] {
        assert!(MapSheet::decode(bad).is_none());
    }
}

#[test]
fn sheet_store_scale_lock_and_corrupt_payload_rejection() {
    let mut store = MapSheetStore::default();
    let a = store
        .create_sheet("base:overworld", -900_000_000_000, 900_000_000_000, 0)
        .unwrap();
    let b = store
        .create_sheet("base:overworld", 900_000_000_000, -900_000_000_000, 2)
        .unwrap();
    assert_eq!(
        store.iter().map(|(&id, _)| id).collect::<Vec<_>>(),
        vec![a, b]
    );

    let locked = store.lock_copy(a).unwrap();
    assert!(store.scale_up(locked).is_err() && store.lock_copy(locked).is_err());
    assert!(store.scale_up(999_999).is_err() && store.lock_copy(999_999).is_err());

    let raw = store.encode();
    assert_eq!(raw, store.encode());
    assert_eq!(MapSheetStore::decode(&raw).unwrap(), store);

    let mut bad_magic = raw.clone();
    bad_magic[0] = b'Z';
    let mut bad_ver = raw.clone();
    bad_ver[4] = 2;
    let mut zero_next = raw.clone();
    zero_next[5..13].copy_from_slice(&0u64.to_le_bytes());
    let mut trailing = raw.clone();
    trailing.push(0);
    let mut dup = Vec::new();
    let one = store.get(a).unwrap().encode();
    dup.extend_from_slice(b"MWMD\x01");
    dup.extend_from_slice(&10u64.to_le_bytes());
    dup.extend_from_slice(&2u32.to_le_bytes());
    for _ in 0..2 {
        dup.extend_from_slice(&(one.len() as u32).to_le_bytes());
        dup.extend_from_slice(&one);
    }
    for bad in [
        &bad_magic[..],
        &bad_ver,
        &zero_next,
        &trailing,
        &raw[..raw.len() - 1],
        &dup,
    ] {
        assert!(MapSheetStore::decode(bad).is_none());
    }
}

#[test]
fn wall_mosaic_facings_rotations_and_corrupt_rejection() {
    let mut sheets = MapSheetStore::default();
    let id = sheets.create_sheet("base:overworld", 0, 0, 0).unwrap();
    sheets
        .get_mut(id)
        .unwrap()
        .set_pixel(0, 0, [250, 120, 30, 255]);

    let mut walls = WallFrameStore::default();
    let frame = |facing, item_key: &str, map_id, rotation| FrameEntry {
        facing,
        item_key: item_key.into(),
        map_id,
        rotation,
    };
    let placements: [([Coord; 3], u8, u8); 4] = [
        ([0, 64, 10], 0, 0),
        ([10, 64, 0], 1, 1),
        ([0, 64, -10], 2, 2),
        ([-10, 64, 0], 3, 3),
    ];
    for (pos, facing, rot) in placements {
        walls.set(pos, frame(facing, "filled_map", Some(id), rot));
    }
    walls.set([1, 64, 10], frame(0, "base:compass", None, 0));
    walls.set([50, 64, 10], frame(0, "filled_map", Some(404), 0));

    assert_eq!(walls.map_tiles().len(), 5);
    let groups = walls.mosaics();
    assert_eq!(groups.len(), 5);
    let last = SHEET_SIZE - 1;
    let corners = [(0, 0), (last, 0), (last, last), (0, last)];
    for group in &groups {
        let img = composite_mosaic(&sheets, group);
        assert_eq!(
            (img.width, img.height),
            (SHEET_SIZE as u32, SHEET_SIZE as u32)
        );
        let tile = group.tiles.get(&(0, 0)).unwrap();
        if tile.map_id == 404 {
            assert!(img.rgba.iter().all(|&b| b == 0));
            continue;
        }
        let (ex, ey) = corners[tile.rotation as usize];
        let off = (ey * SHEET_SIZE + ex) * 4;
        assert_eq!(&img.rgba[off..off + 4], &[250, 120, 30, 255]);
    }

    let raw = walls.encode();
    assert_eq!(WallFrameStore::decode(&raw).unwrap(), walls);
    let mut bad_magic = raw.clone();
    bad_magic[0] = b'X';
    let mut bad_ver = raw.clone();
    bad_ver[4] = 9;
    let mut bad_flag = raw.clone();
    bad_flag[9 + 24 + 2] = 2;
    let mut trailing = raw.clone();
    trailing.push(0);
    for bad in [
        &bad_magic[..],
        &bad_ver,
        &bad_flag,
        &trailing,
        &raw[..raw.len() - 2],
    ] {
        assert!(WallFrameStore::decode(bad).is_none());
    }
}

#[test]
fn instruments_and_coords_handle_far_64bit_boundaries() {
    assert_eq!(decode_map_id(&encode_map_id(u64::MAX)), Some(u64::MAX));
    for bad in [&[][..], &[1u8; 7][..], &[1u8; 9][..]] {
        assert_eq!(decode_map_id(bad), None);
    }
    let extreme: [Coord; 3] = [Coord::MIN, 0, Coord::MAX];
    assert_eq!(decode_pos(&encode_pos(extreme)), Some(extreme));
    for bad in [&[][..], &[0u8; 23][..], &[0u8; 25][..]] {
        assert_eq!(decode_pos(bad), None);
    }

    assert_eq!(needle_angle_rad(42, -42, 0.0, Some((42, -42)), 0.5), 0.0);
    assert!((needle_angle_rad(0, 0, 0.0, Some((-100, 0)), 0.0) + FRAC_PI_2).abs() < 1e-4);
    assert!((needle_angle_rad(0, 0, 0.0, Some((0, 100)), 0.0).abs() - PI).abs() < 1e-4);
    let far = (-5_000_000_000, 5_000_000_000);
    assert!(needle_angle_rad(far.0, far.1, 0.0, Some((far.1, far.0)), 0.0).is_finite());
    assert_eq!(clock_phase(-0.25), clock_phase(0.75));
    assert_eq!(clock_phase(1.5), clock_phase(0.5));

    let text = format!("起点 {} 0 {} 终点", Coord::MIN, Coord::MAX);
    let spans = parse_coords(&text);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].pos, [Coord::MIN, 0, Coord::MAX]);
    assert_eq!(
        &text[spans[0].start..spans[0].end],
        format!("{} 0 {}", Coord::MIN, Coord::MAX)
    );
    assert!(parse_coords("-9223372036854775809 0 0").is_empty());
    assert!(parse_coords("0 0 9223372036854775808").is_empty());
}

#[test]
fn region_cache_render_and_overlay_wire_at_far_coords() {
    let seam: Coord = 1_000_000_000_000 - (1_000_000_000_000_i64).rem_euclid(coord(REGION));
    assert_ne!(region_of(seam - 1, 0), region_of(seam, 0));

    let mut cache = MapCache::default();
    let grass = color_of("base:grass");
    for dx in -2..=2 {
        for dz in -2..=2 {
            cache.insert(
                seam + dx,
                dz,
                Column {
                    height: delta(dx, 64),
                    color: grass,
                    water: 0,
                },
            );
        }
    }
    let changed = cache.take_changed();
    assert_eq!(changed.len(), 4);
    assert!(
        changed.windows(2).all(|w| w[0].0 < w[1].0) && cache.take_changed().is_empty(),
        "变更区域顺序须确定"
    );

    let mut restored = MapCache::default();
    for (pos, region) in &changed {
        let back = Region::from_bytes(&region.to_bytes()).expect("区域字节应能解码");
        restored.restore(*pos, back);
    }
    let vp = Viewport::new((seam as f64, 0.0), 1.0, (16, 16));
    assert_eq!(render(&cache, &vp), render(&restored, &vp));

    let bounds = MapBounds::from_viewport(&vp);
    assert_eq!(
        bounds,
        MapBounds::from_corners([bounds.max_x, bounds.max_z], [bounds.min_x, bounds.min_z])
    );
    let m_in = OverlayMarker::new(MarkerKind::Deposit, [seam, 64, 0], [220, 140, 60], "iron");
    let m_out = OverlayMarker::new(
        MarkerKind::Ruin,
        [seam + 500, 64, 500],
        [120, 120, 120],
        "ruin",
    );
    let markers = vec![m_in.clone(), m_out.clone()];
    assert_eq!(query_markers_in_bounds(&markers, bounds).len(), 1);
    let (px, py) = project_to_viewport(&vp, m_in.pos).expect("视野内标记应投影成功");
    assert!((0.0..16.0).contains(&px) && (0.0..16.0).contains(&py));
    assert!(project_to_viewport(&vp, m_out.pos).is_none());

    let badges = vec![
        MarkerBadge::new(m_in, "ore:iron", MarkerStatus::Active, 4),
        MarkerBadge::new(m_out, "ruin:old", MarkerStatus::Pending, 4),
    ];
    assert_eq!(query_badges_in_bounds(&badges, bounds).len(), 1);
    assert_eq!(
        pick_marker_at(&markers, seam + 2, 0, 2).map(|(i, _)| i),
        Some(0)
    );
    assert!(pick_marker_at(&markers, seam + 3, 0, 2).is_none());
    assert_eq!(
        pick_badge_at(&badges, seam + 4, 0, 2).map(|(i, _)| i),
        Some(0)
    );
    assert!(pick_badge_at(&badges, seam + 5, 0, 2).is_none());
    assert!(pick_badge_at(&[], seam, 0, 10).is_none());

    let wide = MapBounds::from_corners([Coord::MIN, Coord::MIN], [Coord::MAX, Coord::MAX]);
    assert_eq!(query_markers_in_bounds(&markers, wide).len(), 2);
}
