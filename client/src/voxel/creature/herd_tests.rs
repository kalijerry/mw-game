//! 合批的分组、挑近处几只和不能合批时的去处。顶点怎么摆由图形后端的测试在显卡上核对。

use super::herd::{CreatureFrame, Herd, MirrorReach};
use super::*;
use crate::voxel::actor_mesh::{actor_meshes, ActorDraw};
use crate::voxel::actors::ActorRenderInstance;
use crate::voxel::ChunkMesh;

fn draw(id: u64, x: f64, species: Species) -> ActorDraw {
    ActorDraw {
        actor: ActorRenderInstance {
            id,
            kind_name: "base:fauna_test".into(),
            pos: [x, 64., 0.5],
            yaw: id as f32,
            tilt: [0.; 2],
            half_width: 0.5,
            height: 1.,
        },
        tile: 0,
        eye_tile: 0,
        skin: None,
        creature: Some(CreatureSkin {
            species,
            tiles: [1, 2, 3, 4, 5, 6],
            down: id % 5 == 0,
            model: None,
        }),
        arrow: None,
        tip: Default::default(),
        anim: Default::default(),
        block_light: 0,
        sky_light: 255,
        hurt: 0.,
    }
}

/// `count` 只混在一起的，每隔 `gap` 格一只。
fn mixed(count: u64, gap: f64) -> Vec<ActorDraw> {
    let each = (0..count).map(|i| draw(i, i as f64 * gap, Species::ALL[i as usize % 7]));
    each.collect()
}

#[test]
fn every_creature_is_drawn_once_with_its_own_shape() {
    // 够多，会分给几个线程算。
    let draws = mixed(4321, 0.5);
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    for _ in 0..2 {
        assert!(herd.pose(&draws, None, 1, &mut frame).is_empty());
        assert_eq!((herd.shapes().len(), frame.runs.len()), (7, 7));
        let mut seen = vec![false; draws.len()];
        let mut next = 0;
        for run in &frame.runs {
            assert_eq!(run.first, next);
            next += run.count;
            for one in &frame.instances[run.first as usize..next as usize] {
                assert_eq!(one.id % 7, u64::from(run.shape), "先见到的种类排在前面");
                assert_eq!(one.feet[0], one.id as f64 * 0.5);
                assert!(!std::mem::replace(&mut seen[one.id as usize], true));
            }
        }
        assert!(seen.into_iter().all(|s| s) && next as usize == frame.instances.len());
    }
    let alone = {
        let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
        herd.pose(&draws[4000..4001], None, 1, &mut frame);
        assert_ne!(herd.revision(), 0);
        frame.instances[0]
    };
    let same = frame.instances.iter().find(|c| c.id == 4000);
    assert_eq!(same, Some(&alone), "和分几份无关");
}

#[test]
fn shapes_with_deeper_joints_and_plain_models_stay_out() {
    let mut deep = draw(1, 0., Species::Hound);
    let book = CreatureBook::parse(pack_tests::DEFAULT_JSON).0;
    let hound = book.get(Species::Hound).expect("默认包有工作犬");
    let mut bent = (*hound).clone();
    bent.bones[Bone::Tail as usize].parent = Some(Bone::Head);
    deep.creature.as_mut().unwrap().model = Some(Arc::new(bent));
    let mut plain = draw(2, 1., Species::Hound);
    plain.creature = None;
    let draws = [deep, plain, draw(3, 2., Species::Hound)];
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    let rest = herd.pose(&draws, None, 1, &mut frame);
    let rest: Vec<_> = rest.iter().map(|d| d.actor.id).collect();
    assert_eq!((rest, frame.instances.len()), (vec![1, 2], 1));
}

/// 每个面的正中离 `eye` 多远，从近到远。
fn distances(meshes: &[ChunkMesh], eye: [f64; 3]) -> Vec<f32> {
    let faces = meshes.iter().flat_map(|m| {
        let origin = Vec3::from(m.key.map(|k| (k * 16) as f32)) - Vec3::from(eye.map(|v| v as f32));
        m.opaque.vertices.chunks(4).map(move |c| {
            let sum: Vec3 = c.iter().map(|v| Vec3::from(v.pos)).sum();
            (origin + sum / 4.).length()
        })
    });
    let mut all: Vec<f32> = faces.collect();
    all.sort_by(f32::total_cmp);
    all
}

#[test]
fn reflections_get_the_same_nearest_faces_from_far_fewer_creatures() {
    let draws = mixed(900, 0.3);
    let mirror = MirrorReach {
        eye: [100., 65., 3.],
        reach: 48.,
        faces: 1000,
    };
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    herd.pose(&draws, Some(mirror), 1, &mut frame);
    let all = distances(&actor_meshes(&draws, 1), mirror.eye);
    let near = distances(&frame.near, mirror.eye);
    assert!(
        near.len() < all.len() / 5,
        "{} 对 {}",
        near.len(),
        all.len()
    );
    assert_eq!(near[..1000], all[..1000]);
    // 面不够多时，够得着的一个不少。
    let few = MirrorReach {
        faces: usize::MAX,
        ..mirror
    };
    herd.pose(&draws, Some(few), 1, &mut frame);
    let inside = |all: Vec<f32>| all.into_iter().filter(|&d| d < 48.).collect::<Vec<_>>();
    assert_eq!(inside(distances(&frame.near, few.eye)), inside(all));
}
