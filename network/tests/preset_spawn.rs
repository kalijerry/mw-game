//! 自定义世界预设（放大化、大群系、单一群系、边界层厚超平坦）建档与首次入场回归测试。

use anyhow::Result;
use mw_coord::Coord;
use mw_network::{
    authority::{
        create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
        NewWorldSpec, PlayerMove,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_world::BlockPos;
use std::path::Path;

async fn open_and_join(dir: &Path) -> Result<([f64; 3], [f64; 3])> {
    let meta = mw_save::read_world_meta(dir)?;
    let [x, y, z] = meta
        .spawn
        .ok_or_else(|| anyhow::anyhow!("world has no spawn point"))?;
    let (x, y, z) = (x as Coord, y as Coord, z as Coord);
    let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y.saturating_add(dy), z).chunk());
    let ticket = [73u8; 32];
    let grants = AuthorityGrants::for_owner(&ticket, "player", near.into())?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, grants))?;
    let id_dir = tempfile::tempdir()?;
    let id = Identity::load_or_create(id_dir.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), ticket);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });

    let spawned = client.fetch_spawn(Mode::Tcp).await;
    let joined = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await;

    handle.abort();
    drop(client);
    auth.close();

    let spawn = spawned?;
    let (_, presence) = joined?;
    Ok((spawn.feet, presence.pose.feet))
}

fn create_preset_world(dir: &Path, seed: i64, preset: &str) -> Result<[i64; 3]> {
    let spec = NewWorldSpec {
        preset: preset.to_owned(),
        ..NewWorldSpec::new(seed)
    };
    create_world_with(dir, &spec)
}

#[tokio::test]
async fn amplified_large_biomes_and_single_biome_worlds_join_cleanly() -> Result<()> {
    let cases = [
        (0, mw_worldgen::AMPLIFIED_PRESET),
        (1, mw_worldgen::AMPLIFIED_PRESET),
        (42, mw_worldgen::AMPLIFIED_PRESET),
        (2026, mw_worldgen::AMPLIFIED_PRESET),
        (42, mw_worldgen::LARGE_BIOMES_PRESET),
        (42, "single_biome:meadow"),
        (42, "single_biome:steam_forest"),
        (42, "single_biome:tundra"),
        (7, "flat:bedrock*1,stone*14,grass*1"),
    ];
    for (seed, preset) in cases {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("world");
        let created = create_preset_world(&dir, seed, preset)?;
        let (spawn_feet, join_feet) = open_and_join(&dir)
            .await
            .map_err(|e| anyhow::anyhow!("{preset} seed={seed} created={created:?}: {e:#}"))?;
        for feet in [spawn_feet, join_feet] {
            assert!(
                feet.iter().all(|v| v.is_finite()),
                "{preset} seed={seed}: non-finite feet {feet:?}"
            );
            assert!(
                feet[1] >= 1.0,
                "{preset} seed={seed}: unexpected low feet {feet:?}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn stale_standard_spawn_on_amplified_save_recovers_on_join() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("world");
    create_preset_world(&dir, 42, mw_worldgen::AMPLIFIED_PRESET)?;

    // 模拟修复前建档留下的错位出生点（深埋在 cy=0 的实心岩层里）。
    let world_txt = dir.join("world.txt");
    let raw = std::fs::read_to_string(&world_txt)?;
    let rewritten: String = raw
        .lines()
        .map(|line| {
            if line.starts_with("spawn ") {
                "spawn 0 12 0".to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(&world_txt, rewritten)?;

    let (spawn_feet, join_feet) = open_and_join(&dir).await?;
    assert!(
        spawn_feet.iter().all(|v| v.is_finite()) && spawn_feet[1] >= 4.0,
        "stale spawn fetch did not recover: {spawn_feet:?}"
    );
    assert!(
        join_feet.iter().all(|v| v.is_finite()) && join_feet[1] >= 4.0,
        "stale spawn join did not recover: {join_feet:?}"
    );
    Ok(())
}
