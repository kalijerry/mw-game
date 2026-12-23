//! 进程内布景接口：摆方块、装东西、走拍、存盘，以及它没有网络入口。

use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, NewWorldSpec,
};
use mw_world::{ChunkPos, Coord};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn open(dir: &Path) -> Arc<AuthorityService> {
    let grants = AuthorityGrants::for_owner(&[7; 32], "stage", [ChunkPos::new(0, 0, 0)].into())
        .expect("grants");
    AuthorityService::open(AuthorityConfig::from_saved(dir, grants)).expect("open")
}

/// 超平坦世界里摆一条：箱子、机械臂、三格传送带、机械臂、箱子，风车带动。返回两端的件数。
fn run(dir: &Path, beats: usize) -> (u32, u32) {
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(1)
    };
    let spawn = create_world_with(dir, &spec).expect("world");
    let y = spawn[1] as Coord + 1;
    let at = move |x: Coord| [x, y, -9 as Coord];
    let service = open(dir);
    let out = service
        .stage(move |scene| {
            let line = [
                "chest",
                "robot_arm:west",
                "conveyor:west",
                "conveyor:west",
                "conveyor:west",
                "robot_arm:west",
                "chest",
            ];
            for (x, name) in (-1..).zip(line) {
                scene.put(at(x), name)?;
            }
            scene.put([2, y, -10], "wind_hub")?;
            assert_eq!(scene.block(at(1))?.as_deref(), Some("base:conveyor:west"));
            scene.fill(at(-1), 0, "cobble", 64)?;
            scene.beats(beats)?;
            Ok((
                scene.count(at(-1), "cobble")?,
                scene.count(at(5), "cobble")?,
            ))
        })
        .expect("stage");
    service.save_at_boundary(dir).expect("save");
    service.close();
    let service = open(dir);
    let kept = service
        .stage(move |scene| {
            Ok((
                scene.count(at(-1), "cobble")?,
                scene.count(at(5), "cobble")?,
            ))
        })
        .expect("reopen");
    assert_eq!(kept, out, "存盘重开后箱子内容要在");
    service.close();
    out
}

#[test]
fn a_staged_line_runs_and_runs_the_same_twice() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = run(a.path(), 600);
    assert!(first.1 > 0, "货应当运到了另一头：{first:?}");
    assert_eq!(first, run(b.path(), 600));
}

/// 布景请求只能由 `stage.rs` 构造：别处（尤其是网络请求解码）不得发出它。
#[test]
fn no_network_request_can_stage_a_scene() {
    let mut pending = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            pending.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            continue;
        }
        if path.ends_with("authority/stage.rs") || path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        // 分发处只有匹配分支，不构造。
        let built = text.matches("SimRequest::Stage(").count()
            - text.matches("SimRequest::Stage(job) =>").count()
            - text.matches("SimRequest::Stage(_)").count();
        assert_eq!(built, 0, "{path:?} 构造了布景请求");
        assert!(!text.contains(".stage(move"), "{path:?} 在库内发起布景");
    }
}
