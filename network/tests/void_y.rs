//! 主世界虚空阈值 `world.void_y` 的元数据校验与维度隔离集成测试。
//!
//! 期望值按体征规则独立推导：默认 `void_interval_ms = 500`、`void_damage = 4`，
//! 满血 `20` 处于虚空阈值以下并推进 `1000 ms` 会受到 `2` 次虚空伤害（共 `8` 点），剩余 `12` 点。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_mainline::{BLOCK_SANCTUM_PORTAL, VOID_SANCTUM_DIM};
use mw_mod_vitals::{VitalsConfig, VitalsSystem};
use mw_network::authority::{
    create_world_with, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
    CommandPerm, LiveClient, NewWorldSpec, PlayerMove, LOOK_NONE, OWNER,
};
use mw_network::identity::Identity;
use mw_network::save_read::{
    parse_void_y, validate_save_metadata, DEEP_WORLD_VOID_Y, DEFAULT_VOID_Y, VOID_Y_RECORD_KEY,
};
use mw_network::{trust::Trust, Mode, Server};
use mw_runtime::{Reader, StateStore, System};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockPos, Chunk, ChunkPos, Registry};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

const TICKET: [u8; 32] = [62; 32];
const SEED: i64 = 202662;

fn block_reg(dir: &Path) -> Result<Registry> {
    let meta = mw_save::read_world_meta(dir)?;
    let mut reg = Registry::new();
    for name in meta.names.names() {
        if mw_world::BlockRegistry::lookup(&reg, name).is_none() {
            let _ = reg.register(mw_world::BlockDef::solid(name, 1));
        }
    }
    Ok(reg)
}

fn health_of_owner(dir: &Path) -> Result<u32> {
    let mut store = DirStore::open_readonly(dir, &block_reg(dir)?)?;
    let Some(bytes) = store.read_state(&format!("authority-vitals-{}", OWNER.0))? else {
        return Ok(VitalsConfig::default().max_health);
    };
    let mut r = Reader::new(&bytes);
    let bad = |e: String| anyhow!(e);
    assert_eq!((r.u8().map_err(bad)?, r.u64().map_err(bad)?), (1, OWNER.0));
    let (_rev, _has_notice) = (r.u64().map_err(bad)?, r.u8().map_err(bad)?);
    let sys = VitalsSystem::new(VitalsConfig::default())
        .restore(1, r.bytes().map_err(bad)?)
        .map_err(|e| anyhow!(e))?;
    let rec = sys.state().rec(OWNER.0).context("owner vitals missing")?;
    Ok(rec.health())
}

struct Rig {
    home: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
    next_op: AtomicU64,
    lease: AtomicU64,
    deep_spot: [Coord; 3],
}

impl Rig {
    async fn start(void_y: Option<&str>, air_deep_chunk: bool) -> Result<Self> {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        let spec = NewWorldSpec {
            packs: Some(Vec::new()),
            ..NewWorldSpec::new(SEED)
        };
        let spawn = create_world_with(&dir, &spec)?;
        if let Some(raw) = void_y {
            mw_save::manage::set_record(&dir, VOID_Y_RECORD_KEY, raw)?;
        }
        let sc = BlockPos::new(spawn[0], spawn[1], spawn[2]).chunk();
        let deep_spot = [sc.x * 16 + 8, -60, sc.z * 16 + 8];
        let mut initial = BTreeSet::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    initial.insert(ChunkPos::new(sc.x + dx, sc.y + dy, sc.z + dz));
                }
            }
        }
        if air_deep_chunk {
            let mut store = DirStore::open(&dir, &block_reg(&dir)?)?;
            store.begin_batch();
            for cy in [-4, -8, -9] {
                let pos = ChunkPos::new(sc.x, cy, sc.z);
                store.put(pos, &Chunk::default());
                initial.insert(pos);
            }
            ChunkStore::flush(&mut store)?;
        }
        let mut grants = AuthorityGrants::for_owner(&TICKET, "tester", initial)?;
        grants.set_host(OWNER, true);
        let feet = [
            spawn[0] as f64 + 0.5,
            spawn[1] as f64,
            spawn[2] as f64 + 0.5,
        ];
        grants.track_position(OWNER, feet);
        grants.grant_commands(OWNER, [CommandPerm::Tp, CommandPerm::SetBlock]);
        let id = Identity::load_or_create(&home.path().join("id"))?;
        let mut cfg = AuthorityConfig::new(&dir, grants);
        (cfg.packs, cfg.restore_packs, cfg.tick_ms) = (Vec::new(), false, 1_000);
        let auth = AuthorityService::open(cfg)?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
            .await?
            .with_authority(auth.clone());
        let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
        let handle = tokio::spawn(async move {
            let _ = server.run().await;
        });
        Ok(Self {
            home,
            auth,
            client,
            handle,
            next_op: AtomicU64::new(1),
            lease: AtomicU64::new(0),
            deep_spot,
        })
    }

    fn save_dir(&self) -> PathBuf {
        self.home.path().join("save")
    }

    fn next(&self) -> OpId {
        OpId(self.next_op.fetch_add(1, Ordering::Relaxed))
    }

    fn tick(&self, n: u32) -> Result<()> {
        (0..n).try_for_each(|_| self.auth.tick())
    }

    async fn join(&self) -> Result<[f64; 3]> {
        let spawn = self.client.fetch_spawn(Mode::Tcp).await?;
        self.client.set_scope(spawn.scope);
        let (_, joined) = self
            .client
            .update_presence(Mode::Tcp, PlayerMove::default())
            .await?;
        self.lease.store(joined.lease, Ordering::Relaxed);
        let mv = PlayerMove {
            lease: joined.lease,
            sequence: 1,
            pose: Some(joined.pose),
        };
        self.client.update_presence(Mode::Tcp, mv).await?;
        Ok(spawn.feet)
    }

    async fn srv(&self, line: &str) -> Result<String> {
        let reply = self
            .client
            .submit_server_command(Mode::Tcp, self.next(), line)
            .await?;
        Ok(reply.1.message)
    }

    async fn tp_raw(&self, pos: [Coord; 3]) -> Result<()> {
        let keep = PlayerMove {
            lease: self.lease.load(Ordering::Relaxed),
            sequence: PlayerMove::KEEPALIVE,
            pose: None,
        };
        let _ = self.client.update_presence(Mode::Tcp, keep).await;
        self.srv(&format!("/tp {} {} {}", pos[0], pos[1], pos[2]))
            .await?;
        Ok(())
    }

    async fn health(&self) -> Result<u32> {
        let dir = self.save_dir();
        self.auth.save_at_boundary(&dir)?;
        health_of_owner(&dir)
    }
}

#[test]
fn validate_save_metadata_handles_default_valid_and_invalid_void_y() -> Result<()> {
    let dir = tempfile::tempdir()?;
    assert_eq!(parse_void_y(&BTreeMap::new())?, DEFAULT_VOID_Y);
    assert_eq!((DEFAULT_VOID_Y, DEEP_WORLD_VOID_Y), (-32.0, -128.0));
    validate_save_metadata(dir.path(), &WorldMeta::default())?;

    let meta_with = |v: &str| WorldMeta {
        records: [(VOID_Y_RECORD_KEY.into(), v.into())].into(),
        ..WorldMeta::default()
    };
    for (raw, want) in [("-32", -32.0_f32), ("-32.0", -32.0), ("-128", -128.0)]
        .into_iter()
        .chain([("-128.0", -128.0), (" -128 ", -128.0), ("0", 0.0)])
        .chain([
            ("0.0", 0.0),
            ("-0.0", 0.0),
            ("-4096", -4096.0),
            ("-4096.0", -4096.0),
        ])
    {
        let meta = meta_with(raw);
        let got = parse_void_y(&meta.records)?;
        assert_eq!(got, want, "raw={raw:?}");
        assert!(!got.is_sign_negative() || got != 0.0);
        validate_save_metadata(dir.path(), &meta)?;
    }
    let bad_tokens = "-4096.5 -4097 0.1 1 64 NaN nan inf -inf infinity -infinity 1e50 -1e50 abc";
    for bad in bad_tokens.split(' ').chain(["", "   "]) {
        let err = validate_save_metadata(dir.path(), &meta_with(bad))
            .expect_err(&format!("must reject invalid {bad:?}"));
        assert!(
            err.to_string().contains(VOID_Y_RECORD_KEY),
            "{bad:?}: {err}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn default_void_y_triggers_damage_at_minus_60() -> Result<()> {
    let rig = Rig::start(None, true).await?;
    rig.join().await?;
    rig.tick(1)?;
    rig.tp_raw(rig.deep_spot).await?;
    rig.tick(1)?;
    assert_eq!(rig.health().await?, 12);
    rig.handle.abort();
    Ok(())
}

#[tokio::test]
async fn custom_void_y_spares_minus_60_and_damages_at_minus_130() -> Result<()> {
    let rig = Rig::start(Some("-128"), true).await?;
    rig.join().await?;
    let deep = rig.deep_spot;
    let pos = BlockPos::new(deep[0], deep[1], deep[2]).chunk();
    let _ = rig.client.prepare_chunk(Mode::Tcp, pos).await;
    rig.tick(1)?;
    rig.tp_raw(deep).await?;
    rig.tick(3)?;
    assert_eq!(rig.health().await?, 20, "Y=-60 高于 -128 不应受虚空伤害");
    rig.tp_raw([deep[0], -130, deep[2]]).await?;
    rig.tick(1)?;
    assert_eq!(rig.health().await?, 12, "Y=-130 低于 -128 应受虚空伤害");
    rig.handle.abort();
    Ok(())
}

#[tokio::test]
async fn void_sanctum_keeps_default_void_y_when_overworld_is_deeper() -> Result<()> {
    let rig = Rig::start(Some("-128"), false).await?;
    let start = rig.join().await?;
    let portal = [
        start[0].floor() as Coord + 2,
        start[1].floor() as Coord,
        start[2].floor() as Coord,
    ];
    let pc = BlockPos::new(portal[0], portal[1], portal[2]).chunk();
    let _ = rig.client.prepare_chunk(Mode::Tcp, pc).await;
    rig.tick(1)?;
    rig.srv(&format!(
        "/setblock {} {} {} {BLOCK_SANCTUM_PORTAL}",
        portal[0], portal[1], portal[2]
    ))
    .await?;
    let use_cmd = AuthorityCommand::Use {
        pos: portal,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    rig.client
        .submit_command(Mode::Tcp, rig.next(), &use_cmd)
        .await?;
    rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), VOID_SANCTUM_DIM);
    rig.tick(1)?;
    // 圣所维持 -32.0：未加载 Y=-60 区块时仍视为虚空落点，且扣血 2*4=8。
    rig.tp_raw([40, -60, 40]).await?;
    rig.tick(1)?;
    assert_eq!(
        rig.health().await?,
        12,
        "圣所维度在 Y=-60 仍须按 -32.0 扣血"
    );
    rig.handle.abort();
    Ok(())
}
