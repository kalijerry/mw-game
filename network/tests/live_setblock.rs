//! `/setblock` 整合回归：清理空容器并重建正确容器类型、跨区块清掉整机占位格。

use anyhow::Result;
use mw_coord::{coord, Coord};
use mw_mod_containers::Containers;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Body, Chunk, ChunkPos, LocalPos, Registry, AIR};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::chests::{held, items, stored};

const TICKET: [u8; 32] = [53; 32];
const PLAYER: PlayerId = PlayerId(7);
const ORIGIN: [Coord; 3] = [15, 1, 0];
const EMPTY_SPOT: [Coord; 3] = [4, 1, 0];

fn make_blocks() -> Registry {
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:chest", "base:furnace"] {
        blocks.register(BlockDef::solid(name, 1)).unwrap();
    }
    mw_packs::register_machine_bodies(&mut blocks).unwrap();
    blocks
}

fn build_save(dir: &Path, blocks: &Registry, seeded_chests: Option<&Containers>) -> Result<()> {
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [(
            "items.names".into(),
            "base:copper_ore,base:iron_ore,base:chest,base:cobble".into(),
        )]
        .into_iter()
        .collect(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, blocks, meta)?;
    let stone = blocks.lookup("base:stone").unwrap();
    let mut c0 = Chunk::default();
    c0.set(LocalPos::new(0, 0, 0), stone);
    let empty = Chunk::default();
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &c0);
    for chunk in [
        ChunkPos::new(1, 0, 0),
        ChunkPos::new(0, 0, -1),
        ChunkPos::new(1, 0, -1),
    ] {
        store.put(chunk, &empty);
    }
    if let Some(chests) = seeded_chests {
        store.write_state("chests", &chests.encode().unwrap())?;
    }
    store.flush()?;
    Ok(())
}

struct Rig {
    _home: tempfile::TempDir,
    dir: std::path::PathBuf,
    blocks: Registry,
    auth: Arc<AuthorityService>,
    client: LiveClient,
}

async fn rig(seeded: Option<Containers>) -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_blocks();
    build_save(&dir, &blocks, seeded.as_ref())?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for chunk in [
        ChunkPos::new(0, 0, 0),
        ChunkPos::new(1, 0, 0),
        ChunkPos::new(0, 0, -1),
        ChunkPos::new(1, 0, -1),
    ] {
        grants.grant(hash_ticket(&TICKET), PLAYER, 1, chunk)?;
    }
    grants.grant_commands(PLAYER, [CommandPerm::Give, CommandPerm::SetBlock]);
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let trust = Trust::Pinned(id.fingerprint());
    let client = LiveClient::new(server.local_addr(), trust, TICKET);
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        auth,
        client,
    })
}

impl Rig {
    async fn setblock(&self, op: u64, pos: [Coord; 3], block: &str) -> Result<()> {
        let line = format!("/setblock {} {} {} {block}", pos[0], pos[1], pos[2]);
        self.client
            .submit_server_command(Mode::Tcp, OpId(op), &line)
            .await?;
        Ok(())
    }

    fn read_block(&self, pos: [Coord; 3]) -> Result<mw_world::BlockId> {
        self.auth.save_at_boundary(&self.dir)?;
        let mut store = DirStore::open_readonly(&self.dir, &self.blocks)?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let chunk = store.get(at.chunk())?.unwrap_or_default();
        Ok(chunk.get(at.local()))
    }

    fn chests(&self) -> Result<Containers> {
        self.auth.save_at_boundary(&self.dir)?;
        stored(&self.dir, &self.blocks)
    }

    fn furnaces(&self) -> Result<Containers> {
        self.auth.save_at_boundary(&self.dir)?;
        let mut store = DirStore::open_readonly(&self.dir, &self.blocks)?;
        let bytes = store.read_state("furnaces")?.expect("furnaces domain");
        let mut all = Containers::new(items());
        all.decode_furnaces(&bytes).map_err(anyhow::Error::msg)?;
        Ok(all)
    }
}

#[tokio::test]
async fn setblock_air_removes_empty_chest_and_rebuilds_furnace() -> Result<()> {
    let reg = items();
    let mut seeded = Containers::new(reg.clone());
    let mut slots = vec![None; mw_mod_containers::CHEST_SLOTS];
    slots[0] = Some(mw_items::ItemStack::new(reg.id("cobble").unwrap(), 5));
    seeded.insert([2, 1, 0], mw_mod_containers::Chest::from_slots(slots, reg));
    let r = rig(Some(seeded)).await?;

    // 装有物品的箱子仍被拒绝覆盖，内容完整保留。
    assert!(r.setblock(2, [2, 1, 0], "base:air").await.is_err());
    assert_eq!(held(&r.chests()?, [2, 1, 0], "cobble"), Some(5));

    // 空箱 -> 空气：旧容器必须被移除。
    r.setblock(3, EMPTY_SPOT, "base:chest").await?;
    assert!(r.chests()?.get(EMPTY_SPOT).is_some_and(|c| !c.is_furnace()));
    r.setblock(4, EMPTY_SPOT, "base:air").await?;
    assert!(r.chests()?.get(EMPTY_SPOT).is_none());

    // 再放置熔炉：容器必须为熔炉（落在 furnaces 域而非 chests 域），且查询快照能按熔炉格式解码。
    r.setblock(5, EMPTY_SPOT, "base:furnace").await?;
    assert!(r.chests()?.get(EMPTY_SPOT).is_none());
    assert!(r
        .furnaces()?
        .get(EMPTY_SPOT)
        .is_some_and(|c| c.is_furnace()));
    let (_, snap) = r.client.fetch_container(Mode::Tcp, EMPTY_SPOT).await?;
    let bytes = snap.data.expect("furnace snapshot");
    let mut decoded = Containers::new(items());
    decoded
        .decode_furnaces(&bytes)
        .map_err(|e| anyhow::anyhow!(e))?;
    assert!(decoded.get(EMPTY_SPOT).is_some_and(|c| c.is_furnace()));

    // 空箱直接换熔炉：也应重建为熔炉容器。
    let swap = [5, 1, 0];
    r.setblock(6, swap, "base:chest").await?;
    assert!(r.chests()?.get(swap).is_some_and(|c| !c.is_furnace()));
    r.setblock(7, swap, "base:furnace").await?;
    assert!(r.chests()?.get(swap).is_none());
    assert!(r.furnaces()?.get(swap).is_some_and(|c| c.is_furnace()));
    Ok(())
}

#[tokio::test]
async fn setblock_clears_multiblock_placeholders_across_chunks() -> Result<()> {
    let r = rig(None).await?;
    let north = r.blocks.lookup("base:battery_t3").unwrap();
    let Body::Home(north_cells) = r.blocks.body(north).cloned().unwrap() else {
        panic!("base:battery_t3 should be Body::Home");
    };
    let east = r.blocks.lookup("base:battery_t3:east").unwrap();
    let Body::Home(east_cells) = r.blocks.body(east).cloned().unwrap() else {
        panic!("base:battery_t3:east should be Body::Home");
    };
    let offset = |d: [i32; 3]| {
        [
            ORIGIN[0] + coord(d[0]),
            ORIGIN[1] + coord(d[1]),
            ORIGIN[2] + coord(d[2]),
        ]
    };

    // 放在 x=15 跨 (0,0,0) 与 (1,0,0) 两个区块边界。
    r.setblock(1, ORIGIN, "base:battery_t3").await?;
    assert_eq!(r.read_block(ORIGIN)?, north);
    let mut crossed = false;
    for cell in north_cells.iter() {
        let p = offset(cell.at);
        let id = r.read_block(p)?;
        assert_eq!(r.blocks.body(id), Some(&Body::Fill(cell.link)), "{p:?}");
        if BlockPos::new(p[0], p[1], p[2]).chunk()
            != BlockPos::new(ORIGIN[0], ORIGIN[1], ORIGIN[2]).chunk()
        {
            crossed = true;
        }
    }
    assert!(crossed, "battery_t3 at x=15 must cross chunk boundary");

    // 换朝向：旧占位格清掉，新占位格写齐。
    r.setblock(2, ORIGIN, "base:battery_t3:east").await?;
    assert_eq!(r.read_block(ORIGIN)?, east);
    for cell in north_cells.iter() {
        let p = offset(cell.at);
        let still_east = east_cells.iter().any(|e| e.at == cell.at);
        if !still_east {
            assert_eq!(r.read_block(p)?, AIR, "old fill left at {p:?}");
        }
    }
    for cell in east_cells.iter() {
        let p = offset(cell.at);
        let id = r.read_block(p)?;
        assert_eq!(r.blocks.body(id), Some(&Body::Fill(cell.link)), "{p:?}");
    }

    // 置为空气：主格和跨区块的全部占位格都清成空气。
    r.setblock(3, ORIGIN, "base:air").await?;
    assert_eq!(r.read_block(ORIGIN)?, AIR);
    for cell in east_cells.iter() {
        let p = offset(cell.at);
        assert_eq!(r.read_block(p)?, AIR, "orphan fill left at {p:?}");
    }
    Ok(())
}
