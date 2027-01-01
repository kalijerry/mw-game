//! 逐行复核一次自建场景录制。只需场景包，无需窗口、图形设备或运行中的游戏。
use mw_scene::delivery::tape::{replay, Entry};
use std::{env, fs::File, io::BufReader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let path = args.next().ok_or("需要录制文件路径")?;
    let mut frames = 0u64;
    let mut batches = 0u64;
    let mut geometry = 0usize;
    let mut layers = 0usize;
    let mut bytes = 0usize;
    let catalog = replay(BufReader::new(File::open(path)?), |event| match event {
        Entry::Frame(frame) => frame.picture(|_| frames += 1),
        Entry::Materials(_, t) => layers = t.layers.len(),
        Entry::Resources(batch) => {
            batches += 1;
            geometry += batch.versions.iter().filter(|v| v.geometry).count();
            let c = &batch.changes;
            for mesh in c
                .meshes
                .iter()
                .chain(c.spaces.frames.iter().flat_map(|s| &s.meshes))
            {
                for part in [&mesh.opaque, &mesh.translucent] {
                    bytes += part.vertices.len() * 20 + part.indices.len() * 4;
                }
            }
        }
    })?;
    let full = catalog.snapshot();
    let result = serde_json::json!({"batches":batches,"frames":frames,"geometry_changes":geometry,
        "mesh_bytes":bytes,"layers":layers,"stamp":full.stamp,"residents":full.versions});
    if let Some(expected) = args.next() {
        let expected: serde_json::Value = serde_json::from_reader(File::open(expected)?)?;
        if expected != result {
            return Err("回放结果与预期清单不一致".into());
        }
    }
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
