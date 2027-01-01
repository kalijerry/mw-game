//! 场景交付的时序、恢复和字节布局。
use super::tape::{replay, Entry, Recorder};
use super::*;
use crate::voxel::{lamps::Lamp, ChunkMesh, ChunkVertex, MeshPart, Placement, SpaceId};
use glam::{DVec3, Vec3};

const K: [i64; 3] = [1 << 34, 2, -3];

fn mesh(revision: u64) -> ChunkMesh {
    let vertex = |x, y| ChunkVertex {
        pos: [x, y, 0.],
        normal: 4,
        u: 0,
        v: 0,
        tile: 0,
        block_light: 4,
        sky_light: 8,
        ao: 1,
        flags: 0,
    };
    ChunkMesh {
        key: K,
        revision,
        opaque: MeshPart {
            vertices: vec![vertex(0., 0.), vertex(1., 0.), vertex(0., 1.)],
            indices: vec![0, 1, 2],
        },
        ..Default::default()
    }
}
fn up(rev: u64) -> Changes {
    Changes {
        meshes: vec![mesh(rev)],
        ..Default::default()
    }
}

#[test]
fn sequence_gap_requires_a_snapshot_and_old_loads_cannot_replace_new_ones() {
    let (mut source, mut sink) = (Catalog::default(), Catalog::default());
    let first = source.publish(1, up(9), Clone::clone);
    sink.accept(first.clone()).unwrap();
    let stale = source.publish(1, up(8), Clone::clone);
    assert!(stale.changes.meshes.is_empty());
    let gone = source.publish(
        1,
        Changes {
            removed: vec![K],
            ..Default::default()
        },
        Clone::clone,
    );
    assert_eq!(sink.accept(gone), Err(Reject::Gap));
    assert_eq!(sink.mesh(None, K).unwrap().1.revision, 9);
    let reload = source.publish(1, up(1), Clone::clone);
    assert_eq!(reload.versions[0].load, 4);
    sink.accept(source.snapshot()).unwrap();
    assert_eq!(sink.mesh(None, K).unwrap().0, 4);
    let mut late = source.publish(1, up(10), Clone::clone);
    late.versions[0].load = 1;
    assert_eq!(sink.accept(late), Err(Reject::Stale));
    assert_eq!(sink.mesh(None, K).unwrap().1.revision, 1);
    sink.accept(source.publish(2, up(1), Clone::clone)).unwrap();
    assert_eq!(sink.accept(first), Err(Reject::Stale));
    assert_eq!(
        sink.stamp(),
        Stamp {
            world: 2,
            sequence: 1
        }
    );
}

#[test]
fn one_extraction_many_readers_and_no_geometry_work_for_light_changes() {
    let mut world = Catalog::default();
    let initial = up(1);
    let ptr = initial.meshes[0].opaque.vertices.as_ptr();
    let mut record = Recorder::new(vec![]).unwrap();
    world.publish(1, initial, |b| {
        record.resources(b).unwrap();
        assert_eq!(b.changes.meshes[0].opaque.vertices.as_ptr(), ptr);
    });
    assert_eq!(world.mesh(None, K).unwrap().1.opaque.vertices.as_ptr(), ptr);
    let mut light = up(2);
    light.meshes[0].opaque.vertices[1].block_light = 7;
    light.meshes[0].lamps.push(Lamp {
        at: [1., 2., 3.],
        color: [10; 3],
        level: 5,
        side: [0; 3],
        panel: [0; 2],
    });
    world.publish(1, light, |b| {
        assert!(!b.versions[0].geometry && b.versions[0].lamps);
        record.resources(b).unwrap();
    });
    let mut edit = up(3);
    edit.meshes[0].opaque.indices.swap(1, 2);
    world.publish(1, edit, |b| {
        assert!(b.versions[0].geometry);
        record.resources(b).unwrap();
    });
    let bytes = record.finish().unwrap();
    let copy = replay(&bytes[..], |_| {}).unwrap();
    assert_eq!(copy.snapshot(), world.snapshot());
}

#[test]
fn same_key_reload_and_space_only_movement() {
    let mut store = Catalog::default();
    let id = SpaceId(4);
    let mut part = mesh(7);
    part.key = [0; 3];
    let mut space = SpaceFrame {
        id,
        place: Placement::REST,
        cut: false,
        hidden: false,
        bend: None,
        meshes: vec![part],
        removed: vec![],
    };
    let mut initial = up(1);
    initial.spaces.frames.push(space.clone());
    store.publish(1, initial, |_| {});
    let mut changes = up(1);
    changes.removed.push(K);
    space.meshes.clear();
    space.place.at = DVec3::X;
    changes.spaces.frames.push(space);
    store.publish(1, changes, |b| {
        assert_eq!(b.versions.len(), 1);
        assert_eq!(b.versions[0].load, 2);
    });
    let mut other = Catalog::default();
    other.accept(store.snapshot()).unwrap();
    assert_eq!(other.mesh(Some(id), [0; 3]).unwrap().1.revision, 7);
    assert_eq!(other.snapshot().changes.spaces.frames[0].place.at, DVec3::X);
    let mut del = Changes::default();
    del.spaces.gone.push(id);
    other.accept(store.publish(1, del, Clone::clone)).unwrap();
    assert!(other.mesh(Some(id), [0; 3]).is_none());
}

fn env() -> EnvironmentView {
    EnvironmentView {
        sim_ms: 2200,
        day_index: 2,
        phase_ms: 200,
        day_length_ms: 1000,
        is_night: false,
        weather: "rain".into(),
        sky_light_penalty: 3,
        precipitation: 82,
        wetness: 40,
        thunder: false,
        allow_sleep: false,
    }
}

#[test]
fn drawn_camera_and_presentation_clock_are_independent_of_simulation() {
    let frame = Frame {
        eye: DVec3::new(1e11 + 0.25, 42., 2.),
        forward: Vec3::X,
        up: Vec3::Y,
        seconds: 4.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 75.,
        far: 320.,
    };
    let mut history = History::default();
    let mut view = Camera::drawn(&frame, [100000000000, 0], [1280, 720]);
    let tag = Stamp {
        world: 1,
        sequence: 1,
    };
    let prepare = |h: &History, v, w| h.prepare(w, v, &env(), 4., 0.016, 0.2);
    let first = prepare(&history, view, tag);
    assert!(first.previous.is_none());
    history.submitted(&first);
    view.forward = [0., 0., 1.];
    let next = prepare(&history, view, tag);
    assert_eq!(next.previous, Some(first.view));
    assert_eq!(next.sim_ms, 2200);
    assert_eq!(next.weather, "rain");
    assert!(prepare(
        &history,
        Camera {
            origin: [0; 2],
            ..view
        },
        tag
    )
    .previous
    .is_none());
    assert!(prepare(
        &history,
        Camera {
            size: [800, 600],
            ..view
        },
        tag
    )
    .previous
    .is_none());
    assert!(prepare(&history, view, Stamp { world: 2, ..tag })
        .previous
        .is_none());
    let mut jumped = view;
    jumped.eye[0] += 9.;
    assert!(prepare(&history, jumped, tag).previous.is_none());
    history.invalidate();
    assert!(prepare(&history, view, tag).previous.is_none());

    let mut automatic = Frame {
        fov: 0.,
        far: 0.,
        ..frame
    };
    let at = Camera::drawn(&automatic, [0; 2], [1600, 900]);
    assert!(at.fov_degrees > 50. && at.fov_degrees < 60.);
    assert_eq!(at.far, 220.);
    automatic.fov = 200.;
    assert_eq!(Camera::drawn(&automatic, [0; 2], [10; 2]).fov_degrees, 120.);
    let mut writer = Recorder::new(vec![]).unwrap();
    let mut tiles = materials::TileSet::placeholder(1);
    tiles.surfaces.push(materials::Surface {
        map: vec![2; 1024],
        normals: vec![3; 1024],
        ..Default::default()
    });
    writer.materials(7, &tiles).unwrap();
    Catalog::default().publish(1, up(1), |b| writer.resources(b).unwrap());
    let receipt = Receipt {
        resources: tag,
        frame: 1,
        capabilities: Default::default(),
        coverage: None,
    };
    let actors: Vec<_> = (0..128)
        .map(|id| ActorRenderInstance {
            id,
            kind_name: "base:wanderer".into(),
            pos: [1e11 + id as f64 * 0.25, 43., -5.],
            yaw: 1.,
            tilt: [0.2, 0.],
            half_width: 0.4,
            height: 1.8,
        })
        .collect();
    writer
        .frame(
            &Picture {
                moment: &first,
                actors: &actors,
                scene: &frame,
            },
            receipt,
        )
        .unwrap();
    let buf = writer.finish().unwrap();
    let mut seen = 0;
    replay(&buf[..], |e| match e {
        Entry::Materials(source, t) => {
            assert_eq!(source, 7);
            assert_eq!(t, &tiles);
            seen += 1;
        }
        Entry::Resources(b) => assert_eq!(b.changes.meshes[0], mesh(1)),
        Entry::Frame(f) => f.picture(|p| {
            assert_eq!(p.scene.eye, frame.eye);
            assert_eq!(p.actors, actors);
            assert_eq!(p.moment, &first);
            seen += 1;
        }),
    })
    .unwrap();
    assert_eq!(seen, 2);
    let text = String::from_utf8(buf.clone()).unwrap();
    let row = text.lines().find(|l| l.starts_with("{\"frame\"")).unwrap();
    let duplicate = text
        .replace(row, &format!("{row}\n{row}"))
        .replace("\"frames\":1", "\"frames\":2");
    assert!(replay(duplicate.as_bytes(), |_| {}).is_err());
    assert!(replay(&buf[..buf.len() - 9], |_| {}).is_err());
    assert!(replay(&b"{\"scene_version\":99}\n"[..], |_| {}).is_err());
}
