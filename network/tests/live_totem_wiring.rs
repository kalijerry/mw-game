//! 联机权威不死图腾接线与状态效果同步集成测试（64 位 `Coord`、拒收、步长确定性与重启）。

use anyhow::{anyhow, ensure, Result};
use mw_coord::Coord;
use mw_mod_vitals::{DamageSource, StatusKind, VitalsConfig, VitalsRec, VitalsState, VitalsSystem};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, PlayerMove, PlayerPose,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_player_store::decode_inv;
use mw_runtime::{StateStore, System, Writer};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::{collections::BTreeMap, net::SocketAddr, path::Path};

#[allow(dead_code)]
mod support;
use support::death::{crash, Up};
use support::give;

const TICKET: [u8; 32] = [64; 32];
const STRANGER: [u8; 32] = [99; 32];
const PLAYER: PlayerId = PlayerId(7);
/// 严格超出 `i32::MAX` 的 64 位安全区块坐标。
const FAR_CHUNK: ChunkPos = ChunkPos::new(200_000_000, 0, -200_000_000);
const BASE_X: Coord = FAR_CHUNK.x * 16;
const BASE_Z: Coord = FAR_CHUNK.z * 16;

async fn setup(
    dir: &Path,
    id: &Identity,
    tick_ms: u32,
    effects: &[(StatusKind, u8, u64)],
) -> Result<(Up, SocketAddr)> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:chest", 1)).unwrap();
    let stone = BlockRegistry::lookup(&blocks, "base:stone").unwrap();
    let records = [(
        "items.names".into(),
        "base:copper_ore,base:iron_ore,base:cobble,base:stone".into(),
    )]
    .into();
    let meta = WorldMeta {
        spawn: Some([BASE_X, 9, BASE_Z]),
        records,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    store.begin_batch();
    store.put(FAR_CHUNK, &floor);
    let cfg = VitalsConfig::default();
    let mut rec = VitalsRec::fresh(&cfg);
    rec.snap.health = 1;
    for &(kind, amp, ms) in effects {
        assert!(rec.snap.effects.apply(kind, amp, ms));
    }
    let mut state = VitalsState::new(cfg);
    state.insert(PLAYER.0, rec, 0);
    let body = VitalsSystem::with_state(state).save();
    let (mut w, mut idx) = (Writer::new(), Writer::new());
    w.u8(1).u64(PLAYER.0).u64(1).u8(0).bytes(&body);
    idx.u8(1).u32(1).u64(PLAYER.0);
    store.write_state(&format!("authority-vitals-{}", PLAYER.0), &w.finish())?;
    store.write_state("authority-vitals-index", &idx.finish())?;
    ChunkStore::flush(&mut store)?;
    start(dir, id, tick_ms).await
}

async fn start(dir: &Path, id: &Identity, tick_ms: u32) -> Result<(Up, SocketAddr)> {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&TICKET), PLAYER, 1, FAR_CHUNK)?;
    g.grant_commands(PLAYER, [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(dir, g);
    cfg.tick_ms = tick_ms;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok((
        Up {
            auth,
            client,
            handle,
        },
        addr,
    ))
}

type EffectMap = BTreeMap<u8, (u8, u64)>;

fn parse_status(text: &str) -> Result<(u32, EffectMap)> {
    let mut lines = text.lines();
    let first = lines.next().ok_or_else(|| anyhow!("empty status"))?;
    let health = first
        .split_whitespace()
        .next()
        .ok_or_else(|| anyhow!("missing health"))?
        .parse()?;
    let mut effects = BTreeMap::new();
    for line in lines {
        if let Some(rest) = line.strip_prefix("effect ") {
            let p: Vec<&str> = rest.split_whitespace().collect();
            ensure!(p.len() == 3, "bad effect line: {line}");
            effects.insert(p[0].parse()?, (p[1].parse()?, p[2].parse()?));
        }
    }
    Ok((health, effects))
}

fn inv_cmd(kind: u8, slot: u16, expect_rev: u64) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind,
        slot,
        slot2: 0,
        button: 0,
        expect_rev,
    }
}

async fn totem_hands(client: &LiveClient, mode: Mode) -> Result<(u64, u32, u32)> {
    let (_, snap) = client.fetch_inventory(mode).await?;
    let reg = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let id = reg
        .id("undying_totem")
        .ok_or_else(|| anyhow!("missing undying_totem"))?;
    let inv = decode_inv(&reg, &snap.data)?;
    let main = inv.held().filter(|s| s.item == id).map_or(0, |s| s.count);
    let off = inv
        .off_held()
        .filter(|s| s.item == id)
        .map_or(0, |s| s.count);
    Ok((snap.revision, main, off))
}

async fn equip_totems(c: &LiveClient, main: bool, off: bool) -> Result<()> {
    let mut op = 1u64;
    if off {
        give(c, op, "undying_totem", 1).await?;
        let rev = c.fetch_inventory(Mode::Tcp).await?.1.revision;
        let rev = c
            .submit_command(Mode::Tcp, OpId(op + 1), &inv_cmd(0, 0, rev))
            .await?
            .1
            .revision;
        c.submit_command(Mode::Tcp, OpId(op + 2), &inv_cmd(4, 0, rev))
            .await?;
        op += 3;
    }
    if main {
        give(c, op, "undying_totem", 1).await?;
        let rev = c.fetch_inventory(Mode::Tcp).await?.1.revision;
        c.submit_command(Mode::Tcp, OpId(op + 1), &inv_cmd(3, 0, rev))
            .await?;
    }
    Ok(())
}

async fn lethal_fall(u: &Up) -> Result<()> {
    let (_, joined) = u
        .client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let (x, z) = (BASE_X as f64 + 0.5, BASE_Z as f64 + 0.5);
    for (sequence, y) in (1u64..).zip([8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0]) {
        u.auth.tick()?;
        let pose = PlayerPose {
            feet: [x, y, z],
            ..joined.pose
        };
        let mv = PlayerMove {
            lease: joined.lease,
            sequence,
            pose: Some(pose),
        };
        u.client.update_presence(Mode::Tcp, mv).await?;
    }
    Ok(())
}

#[tokio::test]
async fn totem_saves_from_lethal_fall_at_64bit_coord_and_syncs_effects() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let fx = [
        (StatusKind::Poison, 0, 10_000),
        (StatusKind::NightVision, 0, 10_000),
    ];
    let (u, _) = setup(&home.path().join("save"), &id, 250, &fx).await?;
    equip_totems(&u.client, true, true).await?;
    let (_, main0, off0) = totem_hands(&u.client, Mode::Tcp).await?;
    assert_eq!((main0, off0), (1, 1));
    let (_, n0, s0) = u.client.fetch_status(Mode::Tcp, 0).await?;
    let (hp0, fx0) = parse_status(&s0)?;
    assert_eq!((n0.seq, hp0), (0, 1));
    assert!(fx0.contains_key(&StatusKind::Poison.code()));
    assert!(fx0.contains_key(&StatusKind::NightVision.code()));

    lethal_fall(&u).await?;
    let (_, n1, s1) = u.client.fetch_status(Mode::Quic, 0).await?;
    let (hp1, fx1) = parse_status(&s1)?;
    assert_eq!((n1.seq, hp1), (0, 1), "图腾免死应保留 1 点生命");
    let (_, main1, off1) = totem_hands(&u.client, Mode::Tcp).await?;
    assert_eq!((main1, off1), (0, 1));
    assert!(!fx1.contains_key(&StatusKind::Poison.code()));
    assert!(fx1.contains_key(&StatusKind::NightVision.code()));
    assert_eq!(
        fx1.get(&StatusKind::Regeneration.code()),
        Some(&(1, 45_000))
    );
    assert_eq!(fx1.get(&StatusKind::Absorption.code()), Some(&(1, 5_000)));
    assert_eq!(fx1.get(&StatusKind::FireResist.code()), Some(&(0, 40_000)));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn invalid_requests_are_rejected_and_kill_command_bypasses_totem() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (u, addr) = setup(
        &home.path().join("save"),
        &id,
        250,
        &[(StatusKind::Poison, 0, 10_000)],
    )
    .await?;
    equip_totems(&u.client, false, true).await?;
    let (rev, main, off) = totem_hands(&u.client, Mode::Tcp).await?;
    assert_eq!((main, off), (0, 1));

    let stale = inv_cmd(4, 0, rev.saturating_sub(1).max(1));
    let bad_kind = inv_cmd(250, 0, rev);
    let r1 = u.client.submit_command(Mode::Tcp, OpId(20), &stale).await;
    let r2 = u
        .client
        .submit_command(Mode::Tcp, OpId(21), &bad_kind)
        .await;
    assert!(r1.is_err() && r2.is_err());
    let stranger = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), STRANGER);
    assert!(stranger.fetch_status(Mode::Tcp, 0).await.is_err());
    assert_eq!(totem_hands(&u.client, Mode::Tcp).await?, (rev, 0, 1));

    u.client
        .submit_server_command(Mode::Tcp, OpId(22), "/kill")
        .await?;
    let notice = u.client.fetch_death(Mode::Tcp, 0).await?.1;
    assert_eq!((notice.seq, notice.cause), (1, DamageSource::Command));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn totem_effect_decay_matches_across_steps_and_survives_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut snapshots = Vec::new();
    for (name, tick_ms) in [("fast", 250u32), ("slow", 1000)] {
        let dir = home.path().join(name);
        let (u, _) = setup(&dir, &id, tick_ms, &[(StatusKind::Poison, 0, 10_000)]).await?;
        equip_totems(&u.client, false, true).await?;
        lethal_fall(&u).await?;
        for _ in 0..(5_000 / tick_ms) {
            u.auth.tick()?;
        }
        let (_, n, s) = u.client.fetch_status(Mode::Tcp, 0).await?;
        let parsed = parse_status(&s)?;
        assert_eq!(n.seq, 0);
        assert!(!parsed.1.contains_key(&StatusKind::Absorption.code()));
        assert!(parsed.1.contains_key(&StatusKind::Regeneration.code()));
        assert!(parsed.1.contains_key(&StatusKind::FireResist.code()));
        snapshots.push(parsed.clone());

        u.auth.save_at_boundary(&dir)?;
        crash(u).await;
        let (u, _) = start(&dir, &id, tick_ms).await?;
        let (_, n2, s2) = u.client.fetch_status(Mode::Quic, 0).await?;
        assert_eq!((n2.seq, parse_status(&s2)?), (0, parsed));
        u.handle.abort();
    }
    assert_eq!(snapshots[0], snapshots[1]);
    Ok(())
}
