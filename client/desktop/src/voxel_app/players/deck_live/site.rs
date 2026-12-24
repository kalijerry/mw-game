//! 开场：服务端建超平坦世界，一个创造模式玩家进去放控制器、下“一键搭建”，停服后定好出生点。

use super::rig::{area, Client, AT, START, SURFACE};
use super::{run_one, Host};
use mw_net::SessionCmd;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk};
use std::path::Path;
use std::time::{Duration, Instant};

/// 搭建的人站在控制器南边两格的地面上。
const STAND: [i64; 3] = [8, SURFACE as i64, 62];

pub(super) fn build(home: &Path) {
    // 在另一处世界里搭，搭好只把方块搬过来：环转到哪取决于世界时钟，测试要从零开始的钟。
    let work = home.join("build");
    let save = work.join("save");
    let done = home.join("save");
    let mut spec = NewWorldSpec::new(5);
    spec.preset = "flat".into();
    std::fs::create_dir_all(&work).unwrap();
    for dir in [&save, &done] {
        create_world_with(dir, &spec).unwrap();
    }
    let blocks = mw_play::VoxelGame::open_remote(
        &crate::voxel_pack::models().0,
        mw_net::RemoteChunkSource::pair().0,
        glam::Vec3::ZERO,
        Default::default(),
        Default::default(),
    )
    .unwrap()
    .registry_arc();
    let edit = |dir: &Path, change: &mut dyn FnMut(&mut DirStore)| {
        let mut store = DirStore::open(dir, &*blocks).unwrap();
        change(&mut store);
        store.flush().unwrap();
    };
    let stone = blocks.lookup("base:stone").unwrap();
    let floor = BlockPos::new(STAND[0], STAND[1] - 1, STAND[2]);
    edit(&save, &mut |s| {
        // 服务端只认存过的区块：整片先铺空的，只在脚下垫一块石头，多铺会占住炉子的格子。
        for pos in area() {
            s.put(pos, &Chunk::default());
        }
        let mut ground = Chunk::default();
        ground.set(floor.local(), stone);
        s.put(floor.chunk(), &ground);
        s.update_meta(|m| m.spawn = Some(STAND)).unwrap();
    });

    let host = Host::open(&work);
    let mut builder = Client::join(&host.auth, host.addr, &host.id, 3);
    run_one(&mut builder, "搭建的人进服", 120, |c| {
        c.game.remote_ready() && c.game.block(AT).is_some()
    });
    let put = |c: &mut Client, at: BlockPos, name: &str| {
        let line = format!("/setblock {} {} {} {name}", at.x, at.y, at.z);
        c.session.send_server_command(line);
    };
    builder.session.send_server_command("/gamemode creative");
    put(&mut builder, AT, "base:star_forge_core_controller");
    let controller = builder
        .game
        .registry()
        .lookup("base:star_forge_core_controller");
    run_one(&mut builder, "控制器放下", 60, |c| {
        c.game.block(AT) == controller
    });
    let mut sent: Option<Instant> = None;
    run_one(
        &mut builder,
        "整座放下，只剩搭建的人自己占着的格子",
        600,
        |c| {
            let heard = |what: &str| c.said.iter().any(|line| line.contains(what));
            // 服务端认出控制器要一点时间，没应声就过一阵再下一次单。
            if !heard("直接搭建") && sent.is_none_or(|at| at.elapsed() > Duration::from_secs(10))
            {
                c.session.send(SessionCmd::Crew {
                    post: [AT.x, AT.y, AT.z],
                    order: mw_crew::Order::Build,
                });
                sent = Some(Instant::now());
            }
            heard("被占住") || heard("搭建完成")
        },
    );
    // 人一走，服务端自己把那几格补上。
    drop(builder);
    std::thread::sleep(Duration::from_secs(15));
    host.auth.save_at_boundary(&save).unwrap();
    drop(host);

    let mut built = Vec::new();
    edit(&save, &mut |s| {
        built = area()
            .map(|pos| (pos, s.get(pos).unwrap().unwrap_or_default()))
            .collect();
    });
    let spawn = [START.x, START.y, START.z].map(i64::from);
    edit(&done, &mut |s| {
        for (pos, chunk) in &built {
            let mut chunk = chunk.clone();
            if *pos == START.chunk() {
                chunk.set(START.local(), stone);
            }
            s.put(*pos, &chunk);
        }
        s.update_meta(|m| m.spawn = Some(spawn)).unwrap();
    });
}
