//! 默认包全部造型的简化不变量检查与完整 `Crowd::whole` 面数报告（#7392）。

use glam::Vec3;
use mw_scene::voxel::rig::crowd::{lod_solids, Crowd, Tier, LOD_COUNT};
use mw_scene::voxel::rig::simplify::{solid_bounds, FAR_AABB_TOL, MID_AABB_TOL};
use mw_scene::voxel::rig::{parse, textures, Form, Look, Rig, Slots, Solid};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn union_aabb(solids: &[Solid]) -> Option<(Vec3, Vec3)> {
    let mut iter = solids.iter().map(solid_bounds);
    let (mut lo, mut hi) = iter.next()?;
    for (b_lo, b_hi) in iter {
        lo = lo.min(b_lo);
        hi = hi.max(b_hi);
    }
    Some((lo, hi))
}

fn max_inward_drift(orig: (Vec3, Vec3), simplified: (Vec3, Vec3)) -> f32 {
    let lo_drift = (simplified.0 - orig.0).max(Vec3::ZERO).max_element();
    let hi_drift = (orig.1 - simplified.1).max(Vec3::ZERO).max_element();
    lo_drift.max(hi_drift)
}

/// 估算未遮挡时的三角形数（中远档与 `solid.rs` 粗面片公式一致，用于快速遍历全部默认造型）。
fn solid_tris(s: &Solid, coarse: bool) -> u64 {
    if !s.skin.is_empty() {
        return s
            .skin
            .iter()
            .map(|f| f.verts.len().saturating_sub(2) as u64)
            .sum();
    }
    match s.form {
        Form::Box(_) if coarse => 12,
        Form::Box(b) => {
            let (dx, dy, dz) = (
                (b[3] - b[0]).abs(),
                (b[4] - b[1]).abs(),
                (b[5] - b[2]).abs(),
            );
            let strips = |len: f32| {
                if len <= 16. {
                    2u64
                } else {
                    2 + ((len - 16.) / 14.).ceil() as u64
                }
            };
            let (sx, sy, sz) = (strips(dx), strips(dy), strips(dz));
            4 * (sx * sy + sy * sz + sz * sx)
        }
        Form::Drum(d) => {
            let n = d.sides.clamp(3, if coarse { 8 } else { 32 }) as u64;
            let walls = if d.hollow > 0. { 2 } else { 1 };
            let caps = if coarse { 2 } else { 4 };
            2 * n * (walls + caps)
        }
    }
}

fn solids_tris(solids: &[Solid], coarse: bool) -> u64 {
    solids.iter().map(|s| solid_tris(s, coarse)).sum()
}

fn load_default_pack_rigs() -> BTreeMap<String, Rig> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/packs/default/models/rigs");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("default rigs directory")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "expected default rig json files");
    let mut all = BTreeMap::new();
    for path in files {
        let text = fs::read_to_string(&path).unwrap();
        let parsed = parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (name, rig) in parsed {
            assert!(
                all.insert(name.clone(), rig).is_none(),
                "duplicate rig {name}"
            );
        }
    }
    all
}

fn rig_state_solids(rig: &Rig, look: Look, tier: Tier) -> Vec<Solid> {
    let mut out = Vec::new();
    for group in &rig.groups {
        if group.when.is_empty() || group.when.contains(&look) {
            out.extend(lod_solids(group, tier).into_owned());
        }
    }
    out
}

fn check_group_invariants(name: &str, rig: &Rig) -> (f32, f32) {
    let (mut max_mid, mut max_far) = (0.0f32, 0.0f32);
    for group in &rig.groups {
        if group.solids.is_empty() {
            continue;
        }
        let orig_skin = group.solids.iter().filter(|s| !s.skin.is_empty()).count();
        let orig_glow = group.solids.iter().any(|s| s.glow);
        for (tier, tol) in [(Tier::Mid, MID_AABB_TOL), (Tier::Far, FAR_AABB_TOL)] {
            let kept = lod_solids(group, tier);
            assert!(!kept.is_empty(), "{name}: empty group at {tier:?}");
            assert_eq!(
                kept.iter().filter(|s| !s.skin.is_empty()).count(),
                orig_skin,
                "{name}: lost skin solid at {tier:?}"
            );
            if orig_glow {
                assert!(kept.iter().any(|s| s.glow), "{name}: lost glow at {tier:?}");
            }
            let drift = max_inward_drift(
                union_aabb(&group.solids).unwrap(),
                union_aabb(&kept).unwrap(),
            );
            assert!(
                drift <= tol + 1e-4,
                "{name}: {tier:?} drift {drift} > {tol}"
            );
            if tier == Tier::Mid {
                max_mid = max_mid.max(drift);
            } else {
                max_far = max_far.max(drift);
            }
        }
    }
    for look in [Look::Run, Look::Idle, Look::Fault] {
        let near_s = rig_state_solids(rig, look, Tier::Near);
        if near_s.is_empty() {
            continue;
        }
        for (tier, tol) in [(Tier::Mid, MID_AABB_TOL), (Tier::Far, FAR_AABB_TOL)] {
            let kept = rig_state_solids(rig, look, tier);
            assert!(!kept.is_empty(), "{name}/{look:?}: empty at {tier:?}");
            let drift = max_inward_drift(union_aabb(&near_s).unwrap(), union_aabb(&kept).unwrap());
            assert!(drift <= tol + 1e-4, "{name}/{look:?}: drift {drift}");
        }
    }
    (max_mid, max_far)
}

fn rig_crowd_faces(name: &str, rig: &Rig, slots: &Slots) -> [u64; LOD_COUNT] {
    let single: BTreeMap<String, Rig> = [(name.to_string(), rig.clone())].into();
    let crowd = Crowd::whole(&single, slots);
    let mut faces = [0u64; LOD_COUNT];
    for (idx, mesh) in crowd.shapes().iter().enumerate() {
        faces[idx % LOD_COUNT] += (mesh.indices.len() / 3) as u64;
    }
    faces
}

#[test]
fn default_pack_all_rigs_simplify_and_preserve_silhouette() {
    let rigs = load_default_pack_rigs();
    let mut totals = [0u64; LOD_COUNT];
    let (mut max_mid_drift, mut max_far_drift) = (0.0f32, 0.0f32);
    let mut far_gt_mid = 0usize;

    for (name, rig) in &rigs {
        let (md, fd) = check_group_invariants(name, rig);
        max_mid_drift = max_mid_drift.max(md);
        max_far_drift = max_far_drift.max(fd);
        let mut faces = [0u64; LOD_COUNT];
        for group in &rig.groups {
            for (k, tier) in Tier::ALL.into_iter().enumerate() {
                faces[k] += solids_tris(&lod_solids(group, tier), tier.coarse_mesh());
            }
        }
        for k in 0..LOD_COUNT {
            totals[k] += faces[k];
        }
        if faces[2] > faces[1] {
            far_gt_mid += 1;
        }
    }
    let [near, mid, far] = totals;
    assert!(mid < near && far < mid, "expected far < mid < near");
    assert_eq!(far_gt_mid, 0, "expected far <= mid per rig");

    let slots: Slots = textures(&rigs)
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n, (i + 1) as u16))
        .collect();
    for pilot in ["drying_frame", "sun_still", "frame_loom", "grid_wire_cut"] {
        if let Some(rig) = rigs.get(pilot) {
            let [n, m, f] = rig_crowd_faces(pilot, rig, &slots);
            assert!(
                m < n && f <= m,
                "{pilot}: unexpected mesh faces {n}/{m}/{f}"
            );
        }
    }
    eprintln!(
        "default pack rigs ({}): est faces near={near} mid={mid} ({:.1}% saved) far={far} ({:.1}% saved), max_drift mid={max_mid_drift:.2} far={max_far_drift:.2}",
        rigs.len(),
        (near - mid) as f64 * 100.0 / near as f64,
        (near - far) as f64 * 100.0 / near as f64,
    );
}

/// 完整 827 套造型的实际网格面数报告（debug 较慢，用 `--profile ci-test -- --ignored --nocapture` 运行）。
#[test]
#[ignore]
fn default_pack_crowd_mesh_face_report() {
    let rigs = load_default_pack_rigs();
    let slots: Slots = textures(&rigs)
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n, (i + 1) as u16))
        .collect();
    let mut totals = [0u64; LOD_COUNT];
    let mut worst_mid: Vec<(f64, u64, u64, String)> = Vec::new();
    let mut worst_far: Vec<(f64, u64, u64, String)> = Vec::new();
    for (name, rig) in &rigs {
        let faces = rig_crowd_faces(name, rig, &slots);
        for k in 0..LOD_COUNT {
            totals[k] += faces[k];
        }
        if faces[0] > 0 {
            worst_mid.push((
                faces[1] as f64 / faces[0] as f64,
                faces[0],
                faces[1],
                name.clone(),
            ));
            worst_far.push((
                faces[2] as f64 / faces[0] as f64,
                faces[0],
                faces[2],
                name.clone(),
            ));
        }
        assert!(
            faces[2] <= faces[1],
            "{name}: far {} > mid {}",
            faces[2],
            faces[1]
        );
    }
    worst_mid.sort_by(|a, b| b.0.total_cmp(&a.0));
    worst_far.sort_by(|a, b| b.0.total_cmp(&a.0));
    let [near, mid, far] = totals;
    eprintln!(
        "crowd mesh ({} models): near={near} mid={mid} ({:.1}% saved) far={far} ({:.1}% saved)",
        rigs.len(),
        (near - mid) as f64 * 100.0 / near as f64,
        (near - far) as f64 * 100.0 / near as f64,
    );
    for (label, list) in [("worst_mid", &worst_mid), ("worst_far", &worst_far)] {
        let top: Vec<String> = list
            .iter()
            .take(5)
            .map(|(r, n, t, name)| format!("{name}: {t}/{n} ({:.1}%)", r * 100.0))
            .collect();
        eprintln!("{label}: {}", top.join(", "));
    }
}
