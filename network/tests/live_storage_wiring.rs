//! 联机存储墙/换算抽屉/箱子接线集成测试。
//! 覆盖双玩家并发抢取守恒与回放幂等、加深件/打标器容量上限与缺料/越权/旧修订拒收、
//! 以及 64 位 [`Coord`] 远坐标容器编解码与损坏拒收确定性。无 `unsafe`、无墙钟。

use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_containers::{
    cap_of_word, cycle_rank, deepen, drawer_spec, rank_of_word, Chest, Containers, CONVERT_FLAG,
    PORTABLE_FLAG,
};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, LOOK_NONE,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use mw_world::Registry;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::chests::{held, make_save, seeded, stored, CHEST, FAR, FOREIGN, WALLED};
use support::{give, stored_count, POS};

const A: [u8; 32] = [61; 32];
const B: [u8; 32] = [62; 32];
const AT: [Coord; 3] = [1, 1, 0];
const FAR_A: [Coord; 3] = [1_i64 << 42, 64, -(1_i64 << 42)];
const FAR_B: [Coord; 3] = [FAR_A[0] + 1, 64, FAR_A[2]];

struct Rig {
    _home: tempfile::TempDir,
    dir: std::path::PathBuf,
    blocks: Registry,
    auth: Arc<AuthorityService>,
    a: LiveClient,
    b: LiveClient,
}

async fn rig(with_packs: bool, seed_chests: bool) -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let chests = seed_chests.then(seeded);
    let blocks = make_save(&dir, chests.as_ref())?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for (ticket, player) in [(A, 7), (B, 8)] {
        grants.grant(hash_ticket(&ticket), PlayerId(player), 1, POS)?;
        grants.grant_commands(PlayerId(player), [CommandPerm::Give]);
    }
    let mut config = AuthorityConfig::new(&dir, grants);
    if with_packs {
        config.packs = mw_packs::builtin().manifests();
    }
    let auth = AuthorityService::open(config)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let trust = Trust::Pinned(id.fingerprint());
    let (a, b) = (
        LiveClient::new(server.local_addr(), trust.clone(), A),
        LiveClient::new(server.local_addr(), trust, B),
    );
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        auth,
        a,
        b,
    })
}

impl Rig {
    fn count(&self, player: u64, item: &str) -> Result<u32> {
        self.auth.save_at_boundary(&self.dir)?;
        Ok(stored_count(&self.dir, &self.blocks, player, item).unwrap_or(0))
    }

    fn chests(&self) -> Result<Containers> {
        self.auth.save_at_boundary(&self.dir)?;
        stored(&self.dir, &self.blocks)
    }

    async fn send(
        &self,
        who: &LiveClient,
        mode: Mode,
        op: u64,
        cmd: &AuthorityCommand,
    ) -> Result<u64> {
        Ok(who.submit_command(mode, OpId(op), cmd).await?.1.revision)
    }

    async fn place_convert_drawer(&self) -> Result<()> {
        give(&self.a, 1, "drawer_convert", 1).await?;
        let place = AuthorityCommand::PlaceBlock {
            pos: AT,
            block: "base:drawer_convert".into(),
        };
        self.send(&self.a, Mode::Tcp, 2, &place)
            .await
            .context("place drawer")?;
        Ok(())
    }
}

fn container(pos: [Coord; 3], kind: u8, slot: u16, count: u32, rev: u64) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos,
        kind,
        slot,
        count,
        expect_rev: rev,
    }
}

fn use_hand(pos: [Coord; 3], hand: u8) -> AuthorityCommand {
    AuthorityCommand::Use {
        pos,
        face: 2,
        hand,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    }
}

#[tokio::test]
async fn dual_player_drawer_convert_race_and_conservation() -> Result<()> {
    let r = rig(true, false).await?;
    r.place_convert_drawer().await?;
    give(&r.a, 3, "iron_block", 3).await?;
    // 存入 3 块铁块（折算 27 铁锭）。
    let put_rev = r
        .send(&r.a, Mode::Tcp, 4, &container(AT, 1, 0, 3, 0))
        .await?;
    assert_eq!(held(&r.chests()?, AT, "iron_ingot"), Some(27));

    // 双玩家并发各取 2 块（各需 18 锭，总量仅 27 锭）：只能一人成功。
    let take2 = container(AT, 0, 1, 2, put_rev);
    let (ra, rb) = tokio::join!(
        r.send(&r.a, Mode::Quic, 5, &take2),
        r.send(&r.b, Mode::Tcp, 5, &take2)
    );
    assert_eq!(ra.is_ok() as u8 + rb.is_ok() as u8, 1, "{ra:?} {rb:?}");
    let (win_id, lose_id, win_client, lose_client, win_rev) = match (ra, rb) {
        (Ok(rv), Err(_)) => (7, 8, &r.a, &r.b, rv),
        (Err(_), Ok(rv)) => (8, 7, &r.b, &r.a, rv),
        other => anyhow::bail!("unexpected race result: {other:?}"),
    };
    assert_eq!(
        (
            r.count(win_id, "base:iron_block")?,
            r.count(lose_id, "base:iron_block")?
        ),
        (2, 0)
    );
    assert_eq!(held(&r.chests()?, AT, "iron_ingot"), Some(9));

    // 赢家同号重放得到原回执，不再重复扣柜发物。
    assert_eq!(r.send(win_client, Mode::Tcp, 5, &take2).await?, win_rev);
    assert_eq!(r.count(win_id, "base:iron_block")?, 2);

    // 输家换号再取 2 块被拒（缺料）；改取 1 块成功，总额 27 守恒。
    assert!(r
        .send(lose_client, Mode::Tcp, 6, &container(AT, 0, 1, 2, win_rev))
        .await
        .is_err());
    r.send(lose_client, Mode::Tcp, 7, &container(AT, 0, 1, 1, win_rev))
        .await?;
    assert_eq!(r.count(lose_id, "base:iron_block")?, 1);
    assert_eq!(held(&r.chests()?, AT, "iron_ingot"), Some(0));
    Ok(())
}

#[tokio::test]
async fn drawer_depth_kit_labeler_cap_and_missing_material_reject() -> Result<()> {
    let r = rig(true, false).await?;
    r.place_convert_drawer().await?;
    give(&r.a, 3, "drawer_depth_kit", 4).await?;
    for op in 4..7 {
        r.send(&r.a, Mode::Tcp, op, &use_hand(AT, 0)).await?;
    }
    // 第四个加深件拒收；容量固定为 2304 * 4 = 9216。
    assert!(r.send(&r.a, Mode::Tcp, 7, &use_hand(AT, 0)).await.is_err());
    let chest = r.chests()?.get(AT).context("drawer")?.clone();
    assert_eq!((chest.slot_cap(), chest.converting()), (Some(9216), true));

    // 玩家 A 剩余加深件在格 0；由玩家 B 用格 0 的打标器循环切换顺序且保留容量。
    give(&r.b, 8, "labeler", 1).await?;
    for (op, expected) in [(9, 1), (10, -1), (11, 0)] {
        r.send(&r.b, Mode::Tcp, op, &use_hand(AT, 0)).await?;
        let d = r.chests()?.get(AT).context("drawer")?.clone();
        assert_eq!((d.rank(), d.slot_cap()), (expected, Some(9216)));
    }
    // 空柜取物（缺料）与非法数量均拒收，且不改变容量和记录。
    let rev = r.chests()?.revision(AT);
    assert!(r
        .send(&r.a, Mode::Tcp, 12, &container(AT, 0, 0, 1, rev))
        .await
        .is_err());
    assert!(r
        .send(&r.a, Mode::Tcp, 13, &container(AT, 0, 1, 1, rev))
        .await
        .is_err());
    assert_eq!(held(&r.chests()?, AT, "iron_ingot"), Some(0));
    Ok(())
}

#[tokio::test]
async fn chest_unauthorized_walled_far_and_stale_rev_reject() -> Result<()> {
    let r = rig(false, true).await?;
    give(&r.a, 1, "stone", 2).await?;
    let before = r.chests()?.encode().unwrap();
    for (i, pos) in [FAR, WALLED, FOREIGN].into_iter().enumerate() {
        let i = i as u64;
        assert!(r
            .send(&r.a, Mode::Tcp, 10 + i, &container(pos, 0, 0, 1, 0))
            .await
            .is_err());
        assert!(r
            .send(&r.a, Mode::Tcp, 20 + i, &container(pos, 1, 3, 1, 0))
            .await
            .is_err());
    }
    assert_eq!(r.chests()?.encode().unwrap(), before);

    // 两次写入推进修订至 2 后，B 带旧修订 1 请求必须整条拒收。
    let r1 = r
        .send(&r.a, Mode::Quic, 30, &container(CHEST, 1, 5, 2, 0))
        .await?;
    assert_eq!(r1, 1);
    let r2 = r
        .send(&r.a, Mode::Tcp, 31, &container(CHEST, 0, 0, 3, r1))
        .await?;
    assert_eq!(r2, r1 + 1);
    let stale = container(CHEST, 0, 0, 2, r1);
    assert!(r.send(&r.b, Mode::Tcp, 32, &stale).await.is_err());
    assert_eq!(held(&r.chests()?, CHEST, "cobble"), Some(5));
    assert_eq!(held(&r.chests()?, CHEST, "stone"), Some(2));
    assert_eq!(r.count(8, "base:cobble")?, 0);
    // 无 SetBlock 权限的玩家无法通过斜杠命令覆盖容器。
    let line = format!("/setblock {} {} {} base:air", CHEST[0], CHEST[1], CHEST[2]);
    let cmd = r.a.submit_server_command(Mode::Tcp, OpId(33), &line).await;
    assert!(cmd.is_err());
    assert_eq!(held(&r.chests()?, CHEST, "cobble"), Some(5));
    Ok(())
}

#[test]
fn far_coord_64bit_containers_determinism_and_corrupt_reject() -> Result<()> {
    let spec = drawer_spec("base:drawer_convert").context("drawer_convert spec")?;
    assert_eq!((spec.slots, spec.cap, spec.converting), (1, 2304, true));
    assert_eq!(deepen(spec.cap, 2304), Some(4608));
    assert_eq!(deepen(spec.cap, 9216), None);
    let (w1, r1) = cycle_rank(spec.cap | CONVERT_FLAG);
    assert_eq!((r1, rank_of_word(w1), cap_of_word(w1)), (1, 1, 2304));
    let (w2, r2) = cycle_rank(w1 | PORTABLE_FLAG);
    assert_eq!((r2, w2 & PORTABLE_FLAG != 0), (-1, true));

    let items = support::chests::items();
    let cobble = items.id("cobble").context("cobble")?;
    let mut all = Containers::new(items.clone());
    all.insert(
        FAR_A,
        Chest::from_slots(vec![Some(ItemStack::new(cobble, 64))], items.clone()).with_cap_word(w1),
    );
    all.insert(
        FAR_B,
        Chest::from_slots(vec![Some(ItemStack::new(cobble, 19))], items.clone()).with_cap_word(w2),
    );
    let raw = all.encode().map_err(anyhow::Error::msg)?;
    let decoded = Containers::decode(&raw, items.clone()).map_err(anyhow::Error::msg)?;
    assert_eq!(decoded.len(), 2);
    assert_eq!(held(&decoded, FAR_A, "cobble"), Some(64));
    assert_eq!(held(&decoded, FAR_B, "cobble"), Some(19));
    assert_eq!(
        decoded.get(FAR_A).map(Chest::rank),
        Some(1),
        "远坐标 A 与 B 不得截断冲突"
    );
    assert_eq!(decoded.get(FAR_B).map(Chest::rank), Some(-1));
    assert_eq!(decoded.encode().map_err(anyhow::Error::msg)?, raw);

    // 截断或篡改字节必须拒收，不得静默视为空。
    assert!(Containers::decode(&raw[..raw.len() - 1], items.clone()).is_err());
    let mut bad = raw;
    bad[0] ^= 0xFF;
    assert!(Containers::decode(&bad, items).is_err());
    Ok(())
}
