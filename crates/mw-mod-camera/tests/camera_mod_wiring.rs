//! 监控探头与监控屏模组接线测试：清单、双模组装配联动、编解码拒收、步长确定性与远坐标隔离。

use mw_mod_camera::{
    draw_of, encode_spec, layout, next_binding, parse_spec, right_of, Binding, Camera,
    CameraModule, CameraSnapshot, Lost, Panel, Placed, Screen, ScreenModule, ScreenSnapshot, Spec,
    CAMERA_BLOCK, CAMERA_ID, FACINGS, MANIFEST, NAME_MAX, RANGES, SCREEN_BLOCK, SCREEN_ID,
    SPEC_PREFIX,
};
use mw_runtime::sites::Site;
use mw_runtime::{
    coord, from_i64, put3, BlockPos, Coord, MemoryStore, ModuleSet, RawCmd, SemVer, World,
    WorldConfig,
};

fn build_world(seed: u64) -> World {
    let mut set = ModuleSet::new();
    set.add(CameraModule);
    set.add(ScreenModule);
    set.build(WorldConfig {
        seed,
        ..WorldConfig::default()
    })
    .expect("装配探头与监控屏模组")
}

fn send(w: &mut World, target: &str, op: u64, text: &str) -> Result<Vec<u8>, String> {
    let rev = w.revision(target).expect("目标域已注册");
    let cmd = RawCmd {
        player: 1,
        op,
        expected_revision: rev,
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    };
    w.submit(cmd)
        .map(|r| r.output)
        .map_err(|e| format!("{e:?}"))
}

fn cam_at(w: &World, p: [Coord; 3]) -> Option<mw_mod_camera::CameraView> {
    let (_, snap) = w.snapshot::<CameraSnapshot>()?;
    snap.get(&BlockPos::new(p[0], p[1], p[2]))
        .map(|v| (**v).clone())
}

fn scr_at(w: &World, p: [Coord; 3]) -> Option<mw_mod_camera::ScreenView> {
    let (_, snap) = w.snapshot::<ScreenSnapshot>()?;
    snap.get(&BlockPos::new(p[0], p[1], p[2]))
        .map(|v| (**v).clone())
}

fn fp(p: [Coord; 3]) -> String {
    format!("{} {} {}", p[0], p[1], p[2])
}

fn place(w: &mut World, id: &str, op: u64, p: [Coord; 3], extra: &str) {
    let cmd = format!("place {} {extra}", fp(p));
    send(w, id, op, cmd.trim_end()).unwrap();
}

fn pt(x: Coord, y: Coord, z: Coord) -> [Coord; 3] {
    [x, y, z]
}

fn scr(pos: [Coord; 3], face: u8, binding: Binding) -> Placed {
    Placed { pos, face, binding }
}

#[test]
fn manifest_and_dual_module_constants_match_contract() {
    assert_eq!(MANIFEST.id, "camera");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["camera"]);
    assert_eq!(MANIFEST.domains, &[CAMERA_ID, SCREEN_ID]);
    assert_eq!(CAMERA_BLOCK, "base:camera_probe");
    assert_eq!(SCREEN_BLOCK, "base:monitor_screen");
    assert_eq!((FACINGS, RANGES, SPEC_PREFIX), (6, [8, 16, 32], "camera:"));
    assert_eq!(RANGES.map(draw_of), [5, 10, 20]);

    let mut w = build_world(42);
    assert_eq!(
        (w.revision(CAMERA_ID), w.revision(SCREEN_ID)),
        (Some(0), Some(0))
    );
    place(
        &mut w,
        CAMERA_ID,
        1,
        pt(coord(2), coord(3), coord(-4)),
        "4 16",
    );
    // 探头域变更不应推动监控屏域版本号。
    assert_eq!(
        (w.revision(CAMERA_ID), w.revision(SCREEN_ID)),
        (Some(1), Some(0))
    );
    place(&mut w, SCREEN_ID, 2, pt(coord(2), coord(3), coord(-1)), "1");
    assert_eq!(
        (w.revision(CAMERA_ID), w.revision(SCREEN_ID)),
        (Some(1), Some(1))
    );
}

#[test]
fn camera_and_screen_wire_end_to_end_including_lost_target() {
    let mut w = build_world(7);
    let cam_a = pt(coord(0), coord(1), coord(0));
    let cam_b = pt(coord(10), coord(1), coord(0));
    let wall = [
        pt(coord(0), coord(0), coord(5)),
        pt(coord(0), coord(0), coord(6)),
        pt(coord(0), coord(1), coord(5)),
    ];
    place(&mut w, CAMERA_ID, 1, cam_a, "1 8");
    place(&mut w, CAMERA_ID, 2, cam_b, "3 32");
    send(&mut w, CAMERA_ID, 3, "config 0 1 0 camera:name=北廊").unwrap();
    send(&mut w, CAMERA_ID, 4, "power 0 1 0 1 1200").unwrap();
    // 朝东(1)墙面右手边为 -z，相邻格沿 z 方向拼成 2×2 的 L 形墙。
    for (i, p) in wall.into_iter().enumerate() {
        place(&mut w, SCREEN_ID, 10 + i as u64, p, "1");
    }
    send(&mut w, SCREEN_ID, 13, "bind 0 0 5 0 1 0").unwrap();

    let placed: Vec<Placed> = wall
        .iter()
        .map(|&p| {
            let v = scr_at(&w, p).unwrap();
            scr(p, v.face, v.binding)
        })
        .collect();
    let panels = layout(&placed);
    assert_eq!(panels.len(), 3);
    assert!(panels
        .iter()
        .all(|p| p.camera == Some(cam_a) && (p.cols, p.rows) == (2, 2)));
    let want_c = Panel {
        pos: wall[2],
        face: 1,
        camera: Some(cam_a),
        col: 1,
        row: 0,
        cols: 2,
        rows: 2,
    };
    assert_eq!(panels.iter().find(|p| p.pos == wall[2]), Some(&want_c));

    // 拆除 cam_a 后，监控屏仍保留原绑定坐标（无信号依据），轮换跳过已不存在的探头。
    let receipt = send(&mut w, CAMERA_ID, 5, "dismantle 0 1 0").unwrap();
    assert_eq!(
        Lost::decode(&receipt),
        Some(Lost {
            name: "北廊".into(),
            range: 8
        })
    );
    assert!(cam_at(&w, cam_a).is_none());
    assert_eq!(scr_at(&w, wall[0]).unwrap().binding, Binding::Camera(cam_a));

    let alive = [cam_b];
    assert_eq!(next_binding(Some(cam_a), &alive), Binding::Camera(cam_b));
    assert_eq!(next_binding(Some(cam_b), &alive), Binding::Off);
    assert_eq!(next_binding(None, &alive), Binding::Camera(cam_b));

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut loaded = build_world(7);
    loaded.load(&mut store).unwrap();
    assert_eq!(cam_at(&loaded, cam_a), None);
    assert_eq!(cam_at(&loaded, cam_b).unwrap().range, 32);
    assert_eq!(
        scr_at(&loaded, wall[0]).unwrap().binding,
        Binding::Camera(cam_a)
    );
    assert_eq!(scr_at(&loaded, wall[1]).unwrap().binding, Binding::Follow);
}

#[test]
fn codec_round_trip_and_rejects_corrupt_or_illegal_payloads() {
    let max_name = "中".repeat(NAME_MAX);
    let mut cam = Camera::place(&["5", "32"]).unwrap();
    cam.edit("config", &[&format!("camera:name={max_name}")])
        .unwrap();
    cam.edit("power", &["1", &u64::MAX.to_string()]).unwrap();
    let encoded = cam.encode();
    assert_eq!(Camera::decode(&encoded).unwrap(), cam);

    for len in 0..11 {
        assert!(Camera::decode(&encoded[..len]).is_err(), "len={len}");
    }
    for (idx, val) in [(0, 6), (1, 12), (2, 2), (2, 255)] {
        let mut bad = encoded.clone();
        bad[idx] = val;
        assert!(Camera::decode(&bad).is_err(), "idx={idx},val={val}");
    }
    let long_name = "长".repeat(NAME_MAX + 1);
    for bad_name in [&[0xff, 0xfe][..], long_name.as_bytes(), b"gate\n1"] {
        let mut bad = encoded[..11].to_vec();
        bad.extend(bad_name);
        assert!(Camera::decode(&bad).is_err());
    }

    for bad in [&[][..], &[0], &[4, 0], &[0, 3], &[0, 0, 9], &[0, 1, 9]] {
        assert!(Screen::decode(bad).is_err(), "{bad:?}");
    }
    let far = from_i64(-123_456_789_012).unwrap();
    let mut cam_bytes = vec![3, 2];
    put3(&mut cam_bytes, [far, coord(4), coord(-7)]);
    assert!(Screen::decode(&cam_bytes[..cam_bytes.len() - 1]).is_err());
    let mut trailing = cam_bytes.clone();
    trailing.push(0);
    assert!(Screen::decode(&trailing).is_err());
    let decoded = Screen::decode(&cam_bytes).unwrap();
    assert_eq!(decoded.view().face, 3);
    assert_eq!(
        decoded.view().binding,
        Binding::Camera([far, coord(4), coord(-7)])
    );
    assert_eq!(Screen::decode(&decoded.encode()).unwrap(), decoded);

    let empty = Spec::default();
    assert_eq!(encode_spec(&empty), "camera:");
    assert_eq!(parse_spec("camera:"), Some(Ok(empty)));
    assert!(matches!(parse_spec("camera:name=a\tb"), Some(Err(_))));
    let blank = Some(Lost {
        name: "".into(),
        range: 16,
    });
    assert_eq!(Lost::decode(b"lost:16:"), blank);
    for bad in [&b"lost:abc:x"[..], b"lost:16", b"lost:8:\xff"] {
        assert_eq!(Lost::decode(bad), None);
    }
}

#[test]
fn layout_is_order_independent_and_right_of_wraps() {
    for f in 0..4 {
        assert_eq!(right_of(f), right_of(f + 4));
    }
    let (ca, cb) = (pt(1, 0, 0), pt(9, 0, 0));
    let items = [
        scr(pt(0, 0, 0), 3, Binding::Camera(ca)),
        scr(pt(0, 0, 1), 3, Binding::Follow),
        scr(pt(0, 0, 2), 3, Binding::Follow),
        scr(pt(0, 0, 3), 3, Binding::Camera(cb)),
    ];
    let mut reversed = items;
    reversed.reverse();
    assert_eq!(layout(&items), layout(&reversed));
}

#[test]
fn step_splits_are_deterministic_and_far_coords_are_isolated() {
    let run = |steps: &[u64]| {
        let mut w = build_world(99);
        let near = pt(0, 0, 0);
        let fx = from_i64(99_900_000_000).unwrap();
        let (fc, fs) = (pt(fx, 5, -fx), pt(fx, 5, -fx + 2));

        place(&mut w, CAMERA_ID, 1, near, "0 16");
        place(&mut w, CAMERA_ID, 2, fc, "2 32");
        let p_cmd = format!("power {} 1 2500", fp(fc));
        send(&mut w, CAMERA_ID, 3, &p_cmd).unwrap();
        place(&mut w, SCREEN_ID, 4, fs, "2");
        let b_cmd = format!("bind {} {}", fp(fs), fp(fc));
        send(&mut w, SCREEN_ID, 5, &b_cmd).unwrap();

        for &dt in steps {
            w.advance(dt).unwrap();
        }
        // 拆除近处探头不应影响远处探头与监控屏。
        let d_cmd = format!("dismantle {}", fp(near));
        send(&mut w, CAMERA_ID, 6, &d_cmd).unwrap();
        assert!(cam_at(&w, near).is_none());
        let fv = cam_at(&w, fc).unwrap();
        assert!(fv.powered && fv.last_on_ms == 2500);

        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        let mut back = build_world(99);
        back.load(&mut store).unwrap();
        assert_eq!(cam_at(&back, fc), Some(fv));
        let b = scr_at(&back, fs).unwrap().binding;
        assert_eq!(b, Binding::Camera(fc));
        (
            w.digest(),
            back.digest(),
            cam_at(&back, fc),
            scr_at(&back, fs),
        )
    };

    let (a, b, c) = (run(&[1000]), run(&[100; 10]), run(&[37, 63, 400, 500]));
    assert_eq!((&a, &b), (&b, &c));
}
