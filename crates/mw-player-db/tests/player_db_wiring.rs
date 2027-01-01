//! 玩家数据库跨模块接线测试：批次绑定、头校验、WAL 持久性、分片损坏拒绝、
//! `SaveIo` 暂存与不可变语义、64 位床坐标往返以及多世界/多玩家隔离。

use mw_items::{BoundChest, ItemRegistry, ItemStack, PlayerInv, PlayerProgress};
use mw_player_db::{PlayerDb, FILE};
use mw_player_store::{
    BlobPlayers, Mode, PlayerError, PlayerState, PlayerStore, Respawn, MAIN_DIMENSION,
};
use mw_save::generation::SaveIo;
use mw_save::{ChunkStore, DirStore, SaveError, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, BlockId, BlockRegistry};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct NoBlocks;
impl BlockRegistry for NoBlocks {
    fn len(&self) -> usize {
        0
    }
    fn def(&self, _: BlockId) -> Option<&BlockDef> {
        None
    }
    fn lookup(&self, _: &str) -> Option<BlockId> {
        None
    }
}

struct TempWorld(PathBuf);

impl TempWorld {
    fn new(tag: &str) -> Self {
        let seq = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mw-player-db-wiring-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        DirStore::create(&dir, &NoBlocks, WorldMeta::default()).unwrap();
        Self(dir)
    }

    fn db_path(&self) -> PathBuf {
        self.0.join(FILE)
    }

    fn open(&self) -> DirStore {
        DirStore::open(&self.0, &NoBlocks).unwrap()
    }

    fn bind(&self) {
        let mut world = self.open();
        world.begin_batch();
        let _db = PlayerDb::open(&mut world).unwrap();
        world.flush().unwrap();
    }
}

impl Drop for TempWorld {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn items() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"base:stone","name":"石头","category":"block","stack":64}]}"#,
    )
    .unwrap()
}

fn player(
    items: &ItemRegistry,
    id: u64,
    rev: u64,
    count: u32,
    bed: Option<[i64; 3]>,
) -> PlayerState {
    let mut inv = PlayerInv::new();
    let stone = items.id("base:stone").unwrap();
    assert_eq!(inv.give(items, ItemStack::new(stone, count)), None);
    let respawn = bed.map(|b| Respawn {
        position: [b[0] as f64 + 0.5, b[1] as f64, b[2] as f64 + 0.5],
        bed: Some(b),
    });
    PlayerState {
        player: PlayerId(id),
        revision: rev,
        position: [12.5, 64.0, -3.25],
        yaw: 0.75,
        pitch: -0.125,
        respawn,
        mode: Mode::Survival,
        inv,
        health: 18,
        air_ms: 45,
        diet: vec![2, 4, 6],
        dimension: MAIN_DIMENSION.into(),
        at: Vec::new(),
        progress: PlayerProgress::default(),
        bound_chest: BoundChest::default(),
        stats: Vec::new(),
        advancements: Vec::new(),
        journal_rev: None,
    }
}

fn publish(w: &TempWorld, items: &ItemRegistry, states: &[PlayerState]) {
    let mut world = w.open();
    let base = world.generation().unwrap();
    world.begin_batch();
    let mut db = PlayerDb::open(&mut world).unwrap();
    let store = BlobPlayers::open(&mut world, items, &mut db).unwrap();
    store.stage(base, states).unwrap();
    world.flush().unwrap();
}

fn load_one(
    w: &TempWorld,
    items: &ItemRegistry,
    id: u64,
) -> Result<Option<PlayerState>, PlayerError> {
    let mut world = w.open();
    let mut db = PlayerDb::open(&mut world)?;
    BlobPlayers::open(&mut world, items, &mut db)?.load(PlayerId(id))
}

fn header_value(db: &Path, key: &str) -> String {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    conn.query_row("SELECT value FROM header WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .unwrap()
}

fn shard_entries(db: &Path) -> Vec<(String, Vec<u8>)> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut stmt = conn
        .prepare("SELECT name, bytes FROM shards ORDER BY name")
        .unwrap();
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

#[test]
fn open_unbound_world_without_batch_refuses_and_leaves_no_db() {
    let w = TempWorld::new("no-batch");
    let res = PlayerDb::open(&mut w.open());
    assert!(matches!(res, Err(PlayerError::WrongBatch)));
    assert!(!w.db_path().exists(), "未开批次不能创建数据库文件");
}

#[test]
fn unpublished_binding_reuses_header_identity_and_sets_wal_full() {
    let w = TempWorld::new("reuse-header");
    // 第一次打开建库并写绑定，但不发布世界批次。
    {
        let mut world = w.open();
        world.begin_batch();
        let _db = PlayerDb::open(&mut world).unwrap();
    }
    assert!(w.db_path().exists());
    let first_id = header_value(&w.db_path(), "world");
    assert_eq!(header_value(&w.db_path(), "format"), "mw-player-db 1");
    assert!(!first_id.is_empty());

    // 再次开批次打开应沿用已有库身份，发布后无批次也能打开。
    w.bind();
    assert_eq!(header_value(&w.db_path(), "world"), first_id);
    let conn = Connection::open(w.db_path()).unwrap();
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    let sync: i64 = conn
        .query_row("PRAGMA synchronous", [], |r| r.get(0))
        .unwrap();
    assert!(mode.eq_ignore_ascii_case("wal"), "应启用 WAL，实际 {mode}");
    assert_eq!(sync, 2, "synchronous 应为 FULL(2)");
    drop(conn);
    assert!(PlayerDb::open(&mut w.open()).is_ok());
}

#[test]
fn unknown_header_format_is_rejected() {
    let w = TempWorld::new("bad-format");
    w.bind();
    let conn = Connection::open(w.db_path()).unwrap();
    let sql = "UPDATE header SET value='mw-player-db 99' WHERE key='format'";
    conn.execute(sql, []).unwrap();
    drop(conn);
    assert!(matches!(
        PlayerDb::open(&mut w.open()),
        Err(PlayerError::Invalid(_))
    ));
}

#[test]
fn shard_corruption_and_missing_row_are_rejected_not_none() {
    let items = items();
    let w = TempWorld::new("corrupt");
    let far_bed = [50_000_000_000_i64, 64_i64, -50_000_000_000_i64];
    let p = player(&items, 7, 1, 12, Some(far_bed));
    publish(&w, &items, std::slice::from_ref(&p));
    assert_eq!(load_one(&w, &items, 7).unwrap(), Some(p));

    let (name, mut bytes) = shard_entries(&w.db_path()).into_iter().next().unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xff;
    let conn = Connection::open(w.db_path()).unwrap();
    let upd = "UPDATE shards SET bytes=?1 WHERE name=?2";
    conn.execute(upd, rusqlite::params![bytes, name]).unwrap();
    assert!(matches!(
        load_one(&w, &items, 7),
        Err(PlayerError::Save(SaveError::Corrupt(_)))
    ));

    conn.execute("DELETE FROM shards WHERE name=?1", [&name])
        .unwrap();
    assert!(matches!(
        load_one(&w, &items, 7),
        Err(PlayerError::Save(SaveError::Corrupt(_)))
    ));
}

#[test]
fn save_io_staging_immutability_and_remove_semantics() {
    let w = TempWorld::new("save-io");
    w.bind();
    {
        let mut world = w.open();
        let mut db = PlayerDb::open(&mut world).unwrap();
        assert!(matches!(db.read("missing"), Err(SaveError::Corrupt(_))));
        assert_eq!(db.len("missing").unwrap(), None);

        db.write_file("tmp.bin", b"hello").unwrap();
        assert_eq!(db.len("tmp.bin").unwrap(), Some(5));
        assert_eq!(db.read("tmp.bin").unwrap(), b"hello");
        assert!(db.list().unwrap().is_empty());

        db.rename("tmp.bin", "shard.a").unwrap();
        db.fsync_dir().unwrap();
        assert_eq!(db.list().unwrap(), vec!["shard.a".to_string()]);
        assert_eq!(db.read("shard.a").unwrap(), b"hello");

        db.write_file("tmp2.bin", b"other").unwrap();
        assert!(db.rename("tmp2.bin", "shard.a").is_err(), "同键不可覆盖");
        db.remove("tmp2.bin").unwrap();
        db.fsync_dir().unwrap();
        db.write_file("dangling.tmp", b"ghost").unwrap();
    }
    let mut world = w.open();
    let mut db = PlayerDb::open(&mut world).unwrap();
    assert_eq!(db.list().unwrap(), vec!["shard.a".to_string()]);
    assert_eq!(db.len("dangling.tmp").unwrap(), None);
    db.remove("shard.a").unwrap();
    db.fsync_dir().unwrap();
    drop(db);
    assert!(PlayerDb::open(&mut w.open())
        .unwrap()
        .list()
        .unwrap()
        .is_empty());
}

#[test]
fn multi_world_isolation_conflict_rejection_and_determinism() {
    let items = items();
    let a = TempWorld::new("world-a");
    let b = TempWorld::new("world-b");
    let p1 = player(&items, 1, 1, 9, Some([80_000_000_000, 70, -10]));
    let p2 = player(&items, 2, 1, 3, None);
    publish(&a, &items, &[p1.clone(), p2.clone()]);
    publish(&b, &items, std::slice::from_ref(&p1));

    assert_eq!(
        shard_entries(&a.db_path()).into_iter().next().unwrap(),
        shard_entries(&b.db_path()).into_iter().next().unwrap()
    );

    let stale = player(&items, 1, 0, 1, None);
    {
        let mut world = a.open();
        let base = world.generation().unwrap();
        world.begin_batch();
        let mut db = PlayerDb::open(&mut world).unwrap();
        let store = BlobPlayers::open(&mut world, &items, &mut db).unwrap();
        assert!(matches!(
            store.stage(base, std::slice::from_ref(&stale)),
            Err(PlayerError::Conflict(PlayerId(1)))
        ));
    }
    assert_eq!(load_one(&a, &items, 1).unwrap(), Some(p1.clone()));
    assert_eq!(load_one(&a, &items, 2).unwrap(), Some(p2));
    assert_eq!(load_one(&b, &items, 1).unwrap(), Some(p1));
    assert_eq!(load_one(&b, &items, 2).unwrap(), None);
}
