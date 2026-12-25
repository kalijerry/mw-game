//! 纯底座四幕主线端到端集成测试共享脚手架（零玩法包、完整网络协议）。

use super::helpers::{base_items, block_reg, chunks_around, make_grants, TICKET};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_network::authority::{
    create_world_with, AuthorityCommand, AuthorityConfig, AuthorityService, LiveClient,
    MainlineHudSnapshot, MainlineVictorySummary, NewWorldSpec, PlayerMove, WildActor,
    WildlifeClient, LOOK_NONE,
};
use mw_network::identity::Identity;
use mw_network::trust::Trust;
use mw_network::{Mode, Server};
use mw_session::OpId;
use mw_world::BlockPos;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub const SEED: i64 = 202607;

pub struct Rig {
    pub home: tempfile::TempDir,
    pub auth: Arc<AuthorityService>,
    pub client: LiveClient,
    next_op: AtomicU64,
    lease: AtomicU64,
}

impl Rig {
    pub async fn create_and_start() -> Result<Self> {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        // 纯底座世界：显式空玩法包列表。
        let spec = NewWorldSpec {
            packs: Some(Vec::new()),
            ..NewWorldSpec::new(SEED)
        };
        create_world_with(&dir, &spec)?;
        Self::start_on(home, 1).await
    }

    pub async fn start_on(home: tempfile::TempDir, start_op: u64) -> Result<Self> {
        let dir = home.path().join("save");
        let meta = mw_save::read_world_meta(&dir)?;
        let spawn = meta.spawn.unwrap_or([0, 70, 0]);
        let id = Identity::load_or_create(&home.path().join("id"))?;
        let mut cfg = AuthorityConfig::new(&dir, make_grants(spawn)?);
        cfg.packs = Vec::new();
        cfg.restore_packs = false;
        let auth = AuthorityService::open(cfg)?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
            .await?
            .with_authority(auth.clone());
        let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
        tokio::spawn(server.run());
        Ok(Self {
            home,
            auth,
            client,
            next_op: AtomicU64::new(start_op),
            lease: AtomicU64::new(0),
        })
    }

    pub fn save_dir(&self) -> std::path::PathBuf {
        self.home.path().join("save")
    }
    pub fn next(&self) -> OpId {
        OpId(self.next_op.fetch_add(1, Ordering::Relaxed))
    }
    pub fn tick(&self, n: u32) -> Result<()> {
        (0..n).try_for_each(|_| self.auth.tick())
    }

    pub async fn join(&self) -> Result<[f64; 3]> {
        let spawn = self
            .client
            .fetch_spawn(Mode::Tcp)
            .await
            .context("fetch_spawn")?;
        self.client.set_scope(spawn.scope);
        let (_, joined) = self
            .client
            .update_presence(Mode::Tcp, PlayerMove::default())
            .await
            .context("update_presence admit")?;
        self.lease.store(joined.lease, Ordering::Relaxed);
        self.client
            .update_presence(
                Mode::Tcp,
                PlayerMove {
                    lease: joined.lease,
                    sequence: 1,
                    pose: Some(joined.pose),
                },
            )
            .await
            .context("update_presence publish")?;
        Ok(spawn.feet)
    }

    pub async fn keepalive(&self) -> Result<()> {
        let lease = self.lease.load(Ordering::Relaxed);
        if lease != 0 {
            let _ = self
                .client
                .update_presence(
                    Mode::Tcp,
                    PlayerMove {
                        lease,
                        sequence: PlayerMove::KEEPALIVE,
                        pose: None,
                    },
                )
                .await;
        }
        Ok(())
    }

    pub async fn srv(&self, line: &str) -> Result<String> {
        Ok(self
            .client
            .submit_server_command(Mode::Tcp, self.next(), line)
            .await
            .with_context(|| format!("srv `{line}` (dim={})", self.client.scope().dim.as_str()))?
            .1
            .message)
    }

    pub async fn give(&self, item: &str, count: u32) -> Result<()> {
        self.srv(&format!("/give {item} {count}")).await.map(|_| ())
    }

    pub async fn tp(&self, pos: [Coord; 3]) -> Result<()> {
        self.keepalive().await?;
        for c in chunks_around(pos, 1) {
            let _ = self.client.prepare_chunk(Mode::Tcp, c).await;
        }
        self.tick(2)?;
        self.srv(&format!("/tp {} {} {}", pos[0], pos[1], pos[2]))
            .await?;
        self.tick(1)
    }

    pub async fn setblock(&self, pos: [Coord; 3], block: &str) -> Result<()> {
        let _ = self
            .client
            .prepare_chunk(Mode::Tcp, BlockPos::new(pos[0], pos[1], pos[2]).chunk())
            .await;
        self.tick(1)?;
        self.srv(&format!(
            "/setblock {} {} {} {block}",
            pos[0], pos[1], pos[2]
        ))
        .await
        .map(|_| ())
    }

    pub async fn select(&self, slot: u16) -> Result<()> {
        self.cmd(AuthorityCommand::Inv {
            kind: 3,
            slot,
            slot2: 0,
            button: 0,
            expect_rev: 0,
        })
        .await
    }

    pub async fn select_item(&self, key: &str) -> Result<()> {
        let (_, inv_snap) = self.client.fetch_inventory(Mode::Tcp).await?;
        let reg = base_items()?;
        let state = mw_player_store::decode_inv(&reg, &inv_snap.data)?;
        let id = reg.id(key).with_context(|| format!("missing item {key}"))?;
        let slot = state
            .inv
            .slots()
            .iter()
            .position(|s| s.is_some_and(|st| st.item == id))
            .with_context(|| format!("item {key} not in inventory"))?;
        self.select(slot as u16).await
    }

    pub async fn cmd(&self, cmd: AuthorityCommand) -> Result<()> {
        let op = self.next();
        match self.client.submit_command(Mode::Tcp, op, &cmd).await {
            Ok(_) => Ok(()),
            Err(err) => {
                let outcome = self.client.query_command(Mode::Tcp, op, &cmd).await;
                anyhow::bail!("cmd {cmd:?} failed: {err:#}; outcome={outcome:?}");
            }
        }
    }

    pub async fn use_block(&self, pos: [Coord; 3], face: u8) -> Result<()> {
        self.cmd(AuthorityCommand::Use {
            pos,
            face,
            hand: 0,
            look: LOOK_NONE,
            expect_chunk_rev: 0,
        })
        .await
    }

    pub async fn break_block(&self, pos: [Coord; 3]) -> Result<()> {
        self.cmd(AuthorityCommand::Break {
            pos,
            face: 2,
            expect_chunk_rev: 0,
        })
        .await
    }

    pub async fn attack(&self, actor_id: u64) -> Result<()> {
        self.cmd(AuthorityCommand::Attack {
            actor_id,
            seen: None,
            at_ms: 0,
        })
        .await
    }

    pub async fn hud(&self) -> Result<(MainlineHudSnapshot, Option<MainlineVictorySummary>)> {
        let (_, snap, summary) = self
            .client
            .fetch_mainline_view(Mode::Tcp)
            .await
            .context("fetch_mainline_view")?;
        Ok((snap, summary))
    }

    pub async fn count_item(&self, key: &str) -> Result<u32> {
        let (_, inv_snap) = self.client.fetch_inventory(Mode::Tcp).await?;
        let reg = base_items()?;
        let state = mw_player_store::decode_inv(&reg, &inv_snap.data)?;
        let id = reg.id(key).with_context(|| format!("missing item {key}"))?;
        Ok(state.inv.count(id))
    }

    pub async fn find_actor(&self, around: [Coord; 3], kind: &str) -> Result<WildActor> {
        let mut view = WildlifeClient::default();
        let chunks = chunks_around(around, 1);
        for _ in 0..4 {
            self.tick(1)?;
            self.client
                .fetch_wildlife(Mode::Tcp, &mut view, &chunks)
                .await
                .with_context(|| format!("fetch_wildlife {kind} near {around:?}"))?;
            if let Some(found) = view
                .view()
                .into_iter()
                .flat_map(|v| v.actors)
                .find(|a| a.kind == kind)
            {
                return Ok(found);
            }
        }
        anyhow::bail!("actor {kind} not found near {around:?}")
    }

    pub async fn block_name_at(&self, pos: [Coord; 3]) -> Result<String> {
        let bp = BlockPos::new(pos[0], pos[1], pos[2]);
        let _ = self.client.prepare_chunk(Mode::Tcp, bp.chunk()).await;
        self.tick(1)?;
        let meta = mw_save::read_world_meta(&self.save_dir())?;
        let reg = block_reg(&meta);
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, self.next(), bp.chunk(), None, &reg, None)
            .await
            .with_context(|| format!("fetch_scene {pos:?}"))?;
        let id = view.scene().chunk.get(bp.local());
        Ok(meta
            .names
            .names()
            .get(id.0 as usize)
            .cloned()
            .unwrap_or_default())
    }

    pub fn save_and_close(self) -> Result<(tempfile::TempDir, u64)> {
        self.auth.save_at_boundary(&self.save_dir())?;
        self.auth.close();
        Ok((self.home, self.next_op.load(Ordering::Relaxed)))
    }
}
