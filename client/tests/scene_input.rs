//! 只读仓库中的自建场景样本，在没有图形设备和游戏实例时核对每次拆建。
use mw_scene::delivery::tape::{replay, Entry};
use std::{fs::File, io::BufReader, path::Path};

#[test]
fn replay_real_chunk_and_edits_without_game() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/scene-input-v1");
    let input = BufReader::new(File::open(fixture.join("chunk.jsonl")).unwrap());
    let mut revisions = Vec::new();
    let mut layers = 0;
    let mut frames = 0;
    let state = replay(input, |event| match event {
        Entry::Materials(_, tiles) => {
            layers = tiles.layers.len();
            assert_eq!(layers, 11);
            assert_eq!(tiles.surfaces.len(), layers);
            assert!(tiles.surfaces.iter().all(|s| !s.map.is_empty()));
        }
        Entry::Resources(batch) => {
            assert_eq!(batch.full, revisions.is_empty());
            let [m] = batch.changes.meshes.as_slice() else {
                panic!("应当只更新一个区块")
            };
            let v = batch.versions[0];
            assert!(v.geometry);
            assert_eq!(v.load, 1);
            assert_eq!(v.key, [0, 4, -9]);
            assert!(m.translucent.is_empty());
            assert!(m
                .opaque
                .vertices
                .iter()
                .all(|v| usize::from(v.tile) < layers));
            revisions.push((v.revision, m.opaque.vertices.len(), m.opaque.indices.len()));
        }
        Entry::Frame(d) => d.picture(|picture| {
            frames += 1;
            assert_eq!(picture.moment.frame, frames);
            assert_eq!(picture.moment.resources.sequence, frames);
            assert_eq!(picture.moment.view.size, [1280, 720]);
        }),
    })
    .unwrap();
    assert_eq!(
        revisions,
        [(137, 1020, 3006), (177, 1072, 3072), (182, 1044, 3042)]
    );
    assert_eq!(frames, 3);
    let expected: serde_json::Value =
        serde_json::from_reader(File::open(fixture.join("chunk.expected.json")).unwrap()).unwrap();
    assert_eq!(
        serde_json::json!(state.snapshot().versions),
        expected["residents"]
    );
}
