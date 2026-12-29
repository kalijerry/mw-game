//! 持久编号地图画、2×2 无边框拼接墙面、旗帜地标、玻璃板锁定与四类探索仪表测试。

use mw_coord::Coord;
use mw_map::{
    cells_per_pixel, clock_phase, composite_mosaic, decode_map_id, decode_pos, encode_map_id,
    encode_pos, needle_angle_rad, snap_center, Column, FrameEntry, MapSheetStore, MapSource,
    SpyglassState, WallFrameStore, MAX_SCALE, SHEET_SIZE, SPYGLASS_FOV_SCALE,
};

struct FlatSource {
    color: [u8; 3],
    water: u8,
}

impl MapSource for FlatSource {
    fn column(&self, _x: Coord, _z: Coord, _near_y: i32) -> Option<Column> {
        Some(Column {
            height: 64,
            color: self.color,
            water: self.water,
        })
    }
}

#[test]
fn five_scales_snap_paint_lock_and_round_trip() {
    assert_eq!(
        (0..=MAX_SCALE).map(cells_per_pixel).collect::<Vec<_>>(),
        vec![1, 2, 4, 8, 16]
    );
    let mut store = MapSheetStore::default();
    let base_x: Coord = 1_000_000_010;
    let base_z: Coord = -2_000_000_005;
    let id = store
        .create_sheet("base:overworld", base_x, base_z, 0)
        .unwrap();
    let grass = FlatSource {
        color: [96, 148, 64],
        water: 0,
    };
    let sheet = store.get_mut(id).unwrap();
    assert_eq!(
        (sheet.center_x, sheet.center_z),
        snap_center(base_x, base_z, 0)
    );
    assert!(sheet.paint_around(&grass, base_x, base_z, 64, 16));
    let before = sheet.explored_count();
    assert!(before > 0);
    assert!(sheet.toggle_banner(base_x, base_z, [220, 40, 40], "营地".into()));
    assert_eq!(sheet.banners.len(), 1);

    // 放大比例保留已有探索数据并生成新编号。
    let scaled_id = store.scale_up(id).unwrap();
    assert_ne!(scaled_id, id);
    assert_eq!(store.get(scaled_id).unwrap().scale, 1);
    assert!(store.get(scaled_id).unwrap().explored_count() > 0);

    // 连续放大到 1:16 后再放大应被拒绝。
    let mut top = scaled_id;
    for expected in 2..=MAX_SCALE {
        top = store.scale_up(top).unwrap();
        assert_eq!(store.get(top).unwrap().scale, expected);
    }
    assert!(store.scale_up(top).is_err());

    // 玻璃板锁定后挖空地表改为水体，原锁定地图的像素和版本保持不变。
    let locked_id = store.lock_copy(id).unwrap();
    let locked_snap = store.get(locked_id).unwrap().clone();
    let water = FlatSource {
        color: [48, 92, 168],
        water: 6,
    };
    assert!(!store
        .get_mut(locked_id)
        .unwrap()
        .paint_around(&water, base_x, base_z, 64, 24));
    assert!(!store.get_mut(locked_id).unwrap().toggle_banner(
        base_x,
        base_z,
        [0, 0, 0],
        String::new()
    ));
    assert_eq!(store.get(locked_id).unwrap(), &locked_snap);
    // 而未锁定的原图（以及共享同一编号的复制分身）会随地形改动继续更新。
    assert!(store
        .get_mut(id)
        .unwrap()
        .paint_around(&water, base_x, base_z, 64, 24));
    assert_ne!(
        store.get(id).unwrap().pixels,
        store.get(locked_id).unwrap().pixels
    );

    // 整库序列化/反序列化往返无损。
    let raw = store.encode();
    let restored = MapSheetStore::decode(&raw).unwrap();
    assert_eq!(restored, store);
}

#[test]
fn wall_mosaic_2x2_stitches_borderlessly_and_persists() {
    let mut sheets = MapSheetStore::default();
    let mut walls = WallFrameStore::default();
    let colors = [[200, 30, 30], [30, 200, 30], [30, 30, 200], [220, 200, 40]];
    let coords = [[10_i64, 66, 0], [11, 66, 0], [10, 65, 0], [11, 65, 0]];
    for (idx, pos) in coords.into_iter().enumerate() {
        let id = sheets
            .create_sheet("base:overworld", pos[0] * 128, 0, 0)
            .unwrap();
        let sheet = sheets.get_mut(id).unwrap();
        let c = colors[idx];
        sheet.set_pixel(0, 0, [c[0], c[1], c[2], 255]);
        sheet.set_pixel(SHEET_SIZE - 1, SHEET_SIZE - 1, [c[0], c[1], c[2], 255]);
        walls.set(
            pos,
            FrameEntry {
                facing: 2,
                item_key: "filled_map".into(),
                map_id: Some(id),
                rotation: 0,
            },
        );
    }
    let groups = walls.mosaics();
    assert_eq!(groups.len(), 1);
    assert_eq!((groups[0].cols, groups[0].rows), (2, 2));
    let image = composite_mosaic(&sheets, &groups[0]);
    assert_eq!((image.width, image.height), (256, 256));
    let px = |x: usize, y: usize| {
        let i = (y * 256 + x) * 4;
        [image.rgba[i], image.rgba[i + 1], image.rgba[i + 2]]
    };
    assert_eq!(px(0, 0), colors[0]);
    assert_eq!(px(127, 127), colors[0]);
    assert_eq!(px(128, 0), colors[1]);
    assert_eq!(px(0, 128), colors[2]);
    assert_eq!(px(255, 255), colors[3]);

    let restored = WallFrameStore::decode(&walls.encode()).unwrap();
    assert_eq!(restored, walls);
}

#[test]
fn instruments_compute_compass_clock_spyglass_and_data_keys() {
    assert_eq!(decode_map_id(&encode_map_id(42)), Some(42));
    let far: [Coord; 3] = [1_000_000_000, 72, -999_999_999];
    assert_eq!(decode_pos(&encode_pos(far)), Some(far));

    // 目标在正北（-Z）且面向正北，指针应归零；无目标时随相位旋转。
    let north = needle_angle_rad(0, 0, 0.0, Some((0, -100)), 0.0);
    assert!(north.abs() < 1e-4);
    let east = needle_angle_rad(0, 0, 0.0, Some((100, 0)), 0.0);
    assert!((east - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    assert_ne!(
        needle_angle_rad(0, 0, 0.0, None, 0.0),
        needle_angle_rad(0, 0, 0.0, None, 1.0)
    );

    let noon = clock_phase(0.5);
    assert!(noon.is_day && noon.angle_rad.abs() < 1e-4);
    let midnight = clock_phase(0.0);
    assert!(!midnight.is_day);

    let mut spy = SpyglassState::default();
    assert_eq!(spy.fov_scale(), 1.0);
    let s1 = spy.step(0.1, true);
    assert!(s1 < 1.0 && s1 > SPYGLASS_FOV_SCALE);
    for _ in 0..30 {
        spy.step(0.1, true);
    }
    assert!((spy.fov_scale() - SPYGLASS_FOV_SCALE).abs() < 0.01);
    assert!(spy.active());
    for _ in 0..30 {
        spy.step(0.1, false);
    }
    assert!((spy.fov_scale() - 1.0).abs() < 0.01);
    assert!(!spy.active());
}

#[test]
fn sheet_store_and_wall_reject_corrupt_overflow_and_invalid_facings() {
    let mut store = MapSheetStore::default();
    let id = store.create_sheet("base:overworld", 0, 0, 0).unwrap();
    let mut bytes = store.encode();
    // 篡改 next_id <= max_id 必须拒绝解码。
    bytes[5..13].copy_from_slice(&id.to_le_bytes());
    assert!(MapSheetStore::decode(&bytes).is_none());
    // 篡改 count 超过上限必须拒绝解码。
    let mut huge = store.encode();
    huge[13..17].copy_from_slice(&(u32::MAX).to_le_bytes());
    assert!(MapSheetStore::decode(&huge).is_none());

    // ID 耗尽时拒绝新建/放大/锁定，不得静默覆盖。
    let mut full = MapSheetStore::default();
    let _ = full.create_sheet("base:overworld", 0, 0, 0).unwrap();
    let raw = full.encode();
    let mut bad = raw.clone();
    bad[5..13].copy_from_slice(&u64::MAX.to_le_bytes());
    let mut maxed = MapSheetStore::decode(&bad).unwrap();
    assert!(maxed.create_sheet("base:overworld", 1, 1, 0).is_err());

    // 墙面坐标极端值 i64::MIN 不溢出，非法 facing/rotation 拒绝解码。
    let mut walls = WallFrameStore::default();
    walls.set(
        [Coord::MIN, 0, Coord::MIN],
        FrameEntry {
            facing: 0,
            item_key: "filled_map".into(),
            map_id: Some(1),
            rotation: 0,
        },
    );
    assert_eq!(walls.mosaics().len(), 1);
    let mut wbytes = walls.encode();
    wbytes[9 + 24] = 4; // 非法 facing
    assert!(WallFrameStore::decode(&wbytes).is_none());
    wbytes[9 + 24] = 0;
    wbytes[9 + 25] = 4; // 非法 rotation
    assert!(WallFrameStore::decode(&wbytes).is_none());
}
