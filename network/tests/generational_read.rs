//! 代文件布局存档在联机只读快照与实时权威服务端下的读写一致性测试。

use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
};
use mw_network::identity::Identity;
use mw_network::save_read::{load_consistent_save, PublishOptions};
use mw_network::trust::Trust;
use mw_network::{Mode, Server};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::collections::BTreeSet;

const POS: ChunkPos = ChunkPos::new(0, 0, 0);
const TICKET: [u8; 32] = [42u8; 32];

fn build_gen_save(dir: &std::path::Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        seed: 31,
        spawn: Some([0, 64, 0]),
        records: [(
            "items.names".into(),
            "base:copper,base:iron,base:wood".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 2, 3), BlockId(1));
    store.put(POS, &chunk);

    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut world = set.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 2000 3000 0 0 0 1 4 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

#[test]
fn load_consistent_save_reads_generational_layout() -> Result<()> {
    let dir = tempfile::tempdir()?;
    build_gen_save(dir.path())?;
    let positions = BTreeSet::from([POS]);
    let save = load_consistent_save(dir.path(), &positions, &PublishOptions::default())?;
    assert_eq!(save.meta.seed, 31);
    assert_eq!(save.chunks[&POS].get(LocalPos::new(1, 2, 3)), BlockId(1));
    assert_eq!(save.drops.drops.len(), 1);
    assert_eq!(
        save.item_names,
        vec!["base:copper", "base:iron", "base:wood"]
    );
    Ok(())
}

#[tokio::test]
async fn authority_loads_and_saves_generational_layout_in_single_batch() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    let blocks = build_gen_save(&save_dir)?;
    let gen_before = DirStore::open_readonly(&save_dir, &blocks)?
        .generation()
        .unwrap();

    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 3, POS)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, grants))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());

    let client = LiveClient::new(addr, trust, TICKET);
    let place = AuthorityCommand::PlaceBlock {
        pos: [2, 3, 4],
        block: "base:sand".into(),
    };
    let (_, receipt) = client.submit_command(Mode::Tcp, OpId(10), &place).await?;
    assert_eq!(receipt.placements, 1);

    auth.save_at_boundary(&save_dir)?;
    handle.abort();

    let gen_after = DirStore::open_readonly(&save_dir, &blocks)?
        .generation()
        .unwrap();
    assert_eq!(
        gen_after,
        gen_before + 1,
        "边界保存应将区块、会话账本与运行时域合并为单个新一代"
    );

    let reloaded = load_consistent_save(
        &save_dir,
        &BTreeSet::from([POS]),
        &PublishOptions::default(),
    )?;
    assert_eq!(
        reloaded.chunks[&POS].get(LocalPos::new(2, 3, 4)),
        BlockId(2)
    );
    assert_eq!(reloaded.drops.drops.len(), 1);
    Ok(())
}
