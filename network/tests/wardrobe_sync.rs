//! 独立无图形服务端与两名客户端的造型同步契约测试（MWV3/MWV4 与 0xA6）。
use anyhow::Result;
use mw_network::{
    authority::{
        create_world_with, hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient, NewWorldSpec, OutfitRef, PlayerMove, WardrobeChoice, WardrobeReply,
        MAX_WARDROBE_REQ_BYTES,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos};
use std::path::Path;

const TICKET_A: [u8; 32] = [17; 32];
const TICKET_B: [u8; 32] = [23; 32];

fn trail() -> OutfitRef {
    OutfitRef {
        pack: "field_kit".into(),
        id: "trail".into(),
        version: "1.0.0".into(),
    }
}

fn ranger() -> OutfitRef {
    OutfitRef {
        pack: "builtin".into(),
        id: "ranger".into(),
        version: "1".into(),
    }
}

fn make_grants(spawn: [i64; 3]) -> Result<AuthorityGrants> {
    let center = BlockPos::new(spawn[0], spawn[1], spawn[2]).chunk();
    let chunks: std::collections::BTreeSet<ChunkPos> = (-1..=1)
        .flat_map(|dx| {
            (-1..=1).flat_map(move |dz| {
                (-1..=1).map(move |dy| ChunkPos::new(center.x + dx, center.y + dy, center.z + dz))
            })
        })
        .collect();
    let mut grants = AuthorityGrants::for_owner(&TICKET_A, "甲", chunks.clone())?;
    let digest_b = hash_ticket(&TICKET_B);
    for pos in chunks {
        grants.grant(digest_b, PlayerId(23), 1, pos)?;
    }
    Ok(grants)
}

async fn join_at(client: &LiveClient) -> Result<(u64, mw_network::authority::PlayerPose)> {
    let _ = client.fetch_spawn(Mode::Tcp).await?;
    let (_, joined) = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let mut pose = joined.pose;
    pose.feet[0] += 0.0;
    let (_, pub_ok) = client
        .update_presence(
            Mode::Tcp,
            PlayerMove {
                lease: joined.lease,
                sequence: 1,
                pose: Some(pose),
            },
        )
        .await?;
    Ok((joined.lease, pub_ok.pose))
}

async fn poll(
    client: &LiveClient,
    lease: u64,
    sequence: u64,
    pose: mw_network::authority::PlayerPose,
) -> Result<mw_network::authority::Presence> {
    let (_, p) = client
        .update_presence(
            Mode::Tcp,
            PlayerMove {
                lease,
                sequence,
                pose: Some(pose),
            },
        )
        .await?;
    Ok(p)
}

fn init_world(dir: &Path) -> Result<[i64; 3]> {
    let mut spec = NewWorldSpec::new(42);
    spec.packs = Some(Vec::new());
    create_world_with(dir, &spec)
}

#[tokio::test]
async fn wardrobe_share_validate_reconnect_and_not_persisted() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let world_dir = temp.path().join("world");
    let spawn = init_world(&world_dir)?;
    let grants = make_grants(spawn)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&world_dir, grants))?;
    let id = Identity::load_or_create(temp.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let task = tokio::spawn(server.run());
    let fp = id.fingerprint();
    let a = LiveClient::new(addr, Trust::Pinned(fp.clone()), TICKET_A);
    let b = LiveClient::new(addr, Trust::Pinned(fp.clone()), TICKET_B);

    let (lease_a, pose_a) = join_at(&a).await?;
    let (lease_b, pose_b) = join_at(&b).await?;

    // 伪造字段、路径注入与超长负载在服务端被整条拒绝，不改变状态也不递增序号。
    let mut forged = WardrobeChoice::new(Some(trail()))
        .encode()
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    forged.push(23);
    assert_eq!(
        a.set_wardrobe_raw(Mode::Tcp, &forged).await?.1,
        WardrobeReply::Rejected
    );
    let bad_path = vec![
        1, 1, 9, b'f', b'i', b'e', b'l', b'd', b'_', b'k', b'i', b't', 8, b'.', b'.', b'/', b't',
        b'r', b'a', b'i', b'l', 1, b'1',
    ];
    assert_eq!(
        a.set_wardrobe_raw(Mode::Tcp, &bad_path).await?.1,
        WardrobeReply::Rejected
    );
    let oversized = vec![1u8; MAX_WARDROBE_REQ_BYTES + 1];
    assert_eq!(
        a.set_wardrobe_raw(Mode::Tcp, &oversized).await?.1,
        WardrobeReply::Rejected
    );

    // 甲分享自制造型 -> 乙从 0xA6 与 MWV4 看到 join=1, seq=1。
    let (_, r1) = a.set_wardrobe(Mode::Tcp, Some(trail())).await?;
    let WardrobeReply::Accepted { join: j1, seq: 1 } = r1 else {
        panic!("expected join/seq=1, got {r1:?}");
    };
    // 幂等重复发送不递增 seq。
    let (_, r1_dup) = a.set_wardrobe(Mode::Tcp, Some(trail())).await?;
    assert_eq!(r1_dup, WardrobeReply::Accepted { join: j1, seq: 1 });

    let snap_b = poll(&b, lease_b, 2, pose_b)
        .await?
        .wardrobe
        .expect("wardrobe ext");
    assert!(snap_b.full);
    assert_eq!(snap_b.entries.len(), 1);
    assert_eq!(snap_b.entries[0].player, 1);
    assert_eq!(snap_b.entries[0].join, j1);
    assert_eq!(snap_b.entries[0].seq, 1);
    assert_eq!(snap_b.entries[0].look, Some(trail()));

    // 改穿内置款与撤销，随后 MWV4 主动拉取一致。
    assert_eq!(
        a.set_wardrobe(Mode::Tcp, Some(ranger())).await?.1,
        WardrobeReply::Accepted { join: j1, seq: 2 }
    );
    let polled_snap = b
        .fetch_wardrobe_snapshot(Mode::Tcp)
        .await?
        .1
        .expect("enabled");
    assert_eq!(polled_snap.entries[0].look, Some(ranger()));
    assert_eq!(
        a.set_wardrobe(Mode::Tcp, None).await?.1,
        WardrobeReply::Accepted { join: j1, seq: 3 }
    );

    // 重新分享后离开再重连：服务端分配严格更大的 join，且旧状态清空（seq=0, look=None）。
    assert_eq!(
        a.set_wardrobe(Mode::Tcp, Some(trail())).await?.1,
        WardrobeReply::Accepted { join: j1, seq: 4 }
    );
    let _ = a
        .update_presence(
            Mode::Tcp,
            PlayerMove {
                lease: lease_a,
                sequence: 2,
                pose: None,
            },
        )
        .await?;
    assert_eq!(
        a.set_wardrobe(Mode::Tcp, None).await?.1,
        WardrobeReply::Rejected,
        "离场后不得继续修改造型"
    );

    let (lease_a2, _) = join_at(&a).await?;
    let snap_after = b
        .fetch_wardrobe_snapshot(Mode::Tcp)
        .await?
        .1
        .expect("enabled");
    assert_eq!(snap_after.entries.len(), 1);
    assert!(snap_after.entries[0].join > j1);
    assert_eq!(snap_after.entries[0].seq, 0);
    assert_eq!(snap_after.entries[0].look, None);
    let _ = (lease_a2, pose_a);

    // 保存并重开服务端后造型不写入世界存档。
    auth.save_at_boundary(&world_dir)?;
    auth.close();
    task.abort();
    let grants2 = make_grants(spawn)?;
    let auth2 = AuthorityService::open(AuthorityConfig::new(&world_dir, grants2))?;
    let server2 = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth2.clone());
    let addr2 = server2.local_addr();
    let task2 = tokio::spawn(server2.run());
    let a2 = LiveClient::new(addr2, Trust::Pinned(fp.clone()), TICKET_A);
    let b2 = LiveClient::new(addr2, Trust::Pinned(fp), TICKET_B);
    let _ = join_at(&a2).await?;
    let _ = join_at(&b2).await?;
    let restarted = b2
        .fetch_wardrobe_snapshot(Mode::Tcp)
        .await?
        .1
        .expect("enabled");
    assert!(restarted.entries.is_empty());
    auth2.close();
    task2.abort();
    Ok(())
}

#[tokio::test]
async fn server_disabled_mode_keeps_movement_working_with_zero_ext_bytes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let world_dir = temp.path().join("world");
    let spawn = init_world(&world_dir)?;
    let mut cfg = AuthorityConfig::new(&world_dir, make_grants(spawn)?);
    cfg.wardrobe_enabled = false;
    let auth = AuthorityService::open(cfg)?;
    let id = Identity::load_or_create(temp.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let task = tokio::spawn(server.run());
    let fp = id.fingerprint();
    let a = LiveClient::new(addr, Trust::Pinned(fp.clone()), TICKET_A);
    let b = LiveClient::new(addr, Trust::Pinned(fp), TICKET_B);
    let (lease_a, pose_a) = join_at(&a).await?;
    let (lease_b, pose_b) = join_at(&b).await?;
    assert_eq!(
        a.set_wardrobe(Mode::Tcp, Some(trail())).await?.1,
        WardrobeReply::Disabled
    );
    assert_eq!(b.fetch_wardrobe_snapshot(Mode::Tcp).await?.1, None);
    let seen = poll(&b, lease_b, 2, pose_b).await?;
    assert!(seen.wardrobe.is_none());
    assert_eq!(seen.players.len(), 1);
    let _ = (lease_a, pose_a);
    auth.close();
    task.abort();
    Ok(())
}
