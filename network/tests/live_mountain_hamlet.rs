//! 真实平缓山海存档，区域宿主按快照生成小村，玩家抵达时村民在门廊入住。
use anyhow::{Context, Result};
use mw_hamlet::{residents, sites_in, CELL};
use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
    NewWorldSpec, PlayerMove,
};
use mw_network::Mode;
use mw_save::DirStore;
use mw_village::VillageState;
use mw_world::{BlockPos, BlockRegistry, Registry, AIR};
use mw_worldgen::{versioning::read_landscape, Palette, WorldGen};
use std::collections::{BTreeMap, BTreeSet};

#[tokio::test]
async fn generated_smooth_hamlet_has_three_dry_residents() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "ranges:presets/grand_smooth".to_string(),
        ..NewWorldSpec::new(42)
    };
    create_world_with(&dir, &spec)?;
    let meta = mw_save::read_world_meta(&dir)?;
    let def = read_landscape(&meta.records)
        .map_err(anyhow::Error::msg)?
        .context("缺少快照")?;
    let mut scratch = Registry::new();
    let palette = Palette::register(&mut scratch)
        .and_then(|p| p.with_loose_layers(&mut scratch))
        .map_err(anyhow::Error::msg)?;
    let gen = WorldGen::mountains(meta.seed, palette, &def).map_err(anyhow::Error::msg)?;
    let reach = 8 * CELL;
    let site = sites_in(meta.seed, &*gen.height, [-reach; 2], [reach; 2])
        .into_iter()
        .min_by_key(|s| s.x.abs() + s.z.abs())
        .context("没有可住的低地")?;
    let homes = residents(&site);
    let blocks =
        mw_network::save_read::block_registry(meta.names.names().iter().map(String::as_str))?;
    let spawn = [site.x + 3, site.y + 1, site.z];
    // 测试只调整出生点。首批区块与井、房屋、台基均由开服后的加载器放置。
    DirStore::open(&dir, &blocks)?.update_meta(|m| m.spawn = Some(spawn))?;
    let mut watch = BTreeSet::new();
    for [x, y, z] in homes
        .into_iter()
        .chain([spawn, [site.x, site.y + 1, site.z]])
    {
        for dy in -1..=2 {
            watch.insert(BlockPos::new(x, y + dy, z).chunk());
        }
    }
    let ticket = [94; 32];
    let grants = AuthorityGrants::for_owner(&ticket, "player", watch.clone())?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    let client = LiveClient::local(auth.clone(), ticket);
    let (_, here) = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    client
        .update_presence(
            Mode::Tcp,
            PlayerMove {
                lease: here.lease,
                sequence: 1,
                pose: Some(here.pose),
            },
        )
        .await?;
    let requested: Vec<_> = watch.iter().map(|&p| (p, None)).collect();
    let mut chunks = BTreeMap::new();
    let loaded = client.fetch_chunks(Mode::Tcp, &requested, &blocks).await?;
    for (p, view) in watch.into_iter().zip(loaded) {
        let (_, view) = view.context("缺少村庄区块")?;
        chunks.insert(p, view.scene().chunk.clone());
    }
    let at = |x, y, z| {
        let p = BlockPos::new(x, y, z);
        chunks[&p.chunk()].get(p.local())
    };
    assert_eq!(
        Some(at(site.x, site.y, site.z)),
        blocks.lookup("base:water")
    );
    for [x, y, z] in homes {
        assert_eq!(Some(at(x, y - 1, z)), blocks.lookup("base:grass"));
        assert_eq!(at(x, y, z), AIR);
        assert_eq!(at(x, y + 1, z), AIR);
    }
    for _ in 0..80 {
        auth.tick()?;
    }
    let village = VillageState::decode(&client.fetch_village(Mode::Tcp).await?)
        .map_err(anyhow::Error::msg)?;
    assert!(village.is_founded(site.cell));
    let moved_in: BTreeSet<_> = village.members().map(|(_, m)| m.home).collect();
    assert_eq!(moved_in, BTreeSet::from(homes));
    auth.close();
    Ok(())
}
