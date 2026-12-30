//! 联机门网络与地址簿：默认启用并持久化 `gates`、权限隔离、`/gate` 拨号与右键地址簿只读回话。

use anyhow::Result;
use mw_coord::{coord, Coord};
use mw_network::authority::{
    create_world, hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants,
    AuthorityService, CommandPerm, LiveClient, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, Registry, CHUNK_SIZE};

const ADMIN_TICKET: [u8; 32] = [61; 32];
const GUEST_TICKET: [u8; 32] = [62; 32];

fn setup_save(dir: &std::path::Path, seed: i64) -> Result<([Coord; 3], ChunkPos)> {
    let spawn = create_world(dir, seed)?.map(|v| v as Coord);
    let [x, y, z] = spawn.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(x, y, z);
    let mut store = DirStore::open(dir, &Registry::new())?;
    store.put(chunk, &Chunk::default());
    store.flush()?;
    Ok((spawn, chunk))
}

#[test]
fn new_world_enables_gates_and_persists_across_reopen() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let (_, chunk) = setup_save(&dir, 77)?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&ADMIN_TICKET), PlayerId(1), 1, chunk)?;

    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants.clone()))?;
    assert!(auth.requirements().ordered_ids().contains(&"gates"));
    auth.save_at_boundary(&dir)?;
    drop(auth);

    let reopened = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    assert!(reopened.requirements().ordered_ids().contains(&"gates"));
    Ok(())
}

#[tokio::test]
async fn live_gate_commands_permissions_and_address_book_use() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let (spawn, chunk) = setup_save(&dir, 77)?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&ADMIN_TICKET), PlayerId(7), 1, chunk)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give, CommandPerm::Creative]);
    grants.grant(hash_ticket(&GUEST_TICKET), PlayerId(8), 1, chunk)?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let addr = server.local_addr();
    let pin = Trust::Pinned(id.fingerprint());
    let admin = LiveClient::new(addr, pin.clone(), ADMIN_TICKET);
    let guest = LiveClient::new(addr, pin, GUEST_TICKET);
    tokio::spawn(server.run());

    // 普通玩家只读查询允许，写操作被拒。
    let (_, status) = guest
        .submit_server_command(Mode::Tcp, OpId(1), "/gate status")
        .await?;
    assert!(status.message.contains("地址簿为空"), "{}", status.message);
    assert!(guest
        .submit_server_command(Mode::Tcp, OpId(2), "/gate supply 9000 40 50")
        .await
        .is_err());

    let (_, added) = admin
        .submit_server_command(Mode::Tcp, OpId(1), "/gate add 3 outpost")
        .await?;
    let gate_addr = added.message.strip_prefix("ok: ").unwrap().to_owned();
    assert_eq!(gate_addr.len(), 8, "{}", added.message);
    admin
        .submit_server_command(Mode::Tcp, OpId(2), "/gate supply 9000 40 50")
        .await?;
    assert!(admin
        .submit_server_command(Mode::Tcp, OpId(3), "/gate dial 00000000 2")
        .await
        .is_err());
    admin
        .submit_server_command(Mode::Tcp, OpId(4), &format!("/gate dial {gate_addr} 2"))
        .await?;

    // 手持地址簿右键只读回话，显示门标签、地址、拨号中与扣完开门能量后的余额 5000。
    admin
        .submit_server_command(Mode::Tcp, OpId(5), "/give gate_address_book 1")
        .await?;
    let cmd = AuthorityCommand::Use {
        pos: spawn,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    admin.submit_command(Mode::Tcp, OpId(1), &cmd).await?;
    let (_, chat) = admin.fetch_chat(Mode::Tcp, 0, 64).await?;
    assert!(
        chat.messages
            .iter()
            .any(|m| m.text.contains("拨号中") && m.text.contains("能量 5000")),
        "{:?}",
        chat.messages
    );
    assert!(
        chat.messages
            .iter()
            .any(|m| m.text.contains("outpost") && m.text.contains(&gate_addr)),
        "{:?}",
        chat.messages
    );
    Ok(())
}
