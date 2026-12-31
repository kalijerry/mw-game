//! 联机蹲姿眼高回归测试：蹲姿下向下极限距离可破坏目标方块，站立同脚底高度被拒绝。

use anyhow::Result;
use mw_coord::Coord;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandOutcome, LiveClient, PlayerMove, PlayerPose,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry, AIR};
use std::path::Path;

const POS: ChunkPos = ChunkPos::new(0, 0, 0);
const TICKET: [u8; 32] = [64; 32];
const STONE: BlockId = BlockId(1);
const TARGET: [Coord; 3] = [0, 1, 0];
const FEET: [f64; 3] = [0.5, 6.4, 0.5];

fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let meta = WorldMeta {
        // 出生点在 (1.5, 5.0, 0.5) 上方，避免脚下实心块遮挡 [0, 1, 0] 的垂直视线。
        spawn: Some([1, 4, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 4, 0), STONE);
    chunk.set(LocalPos::new(0, 1, 0), STONE);
    store.begin_batch();
    store.put(POS, &chunk);
    store.flush()?;
    Ok(blocks)
}

fn dig(pos: [Coord; 3]) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 2,
        expect_chunk_rev: 0,
    }
}

async fn move_to(
    client: &LiveClient,
    lease: u64,
    sequence: u64,
    crouching: bool,
) -> Result<PlayerPose> {
    let input = PlayerMove {
        lease,
        sequence,
        pose: Some(PlayerPose {
            feet: FEET,
            crouching,
            ..PlayerPose::default()
        }),
    };
    Ok(client.update_presence(Mode::Tcp, input).await?.1.pose)
}

#[tokio::test]
async fn crouched_player_breaks_downward_limit_block_while_standing_is_rejected() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(server.run());

    let (_, join) = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let standing = move_to(&client, join.lease, 1, false).await?;
    assert!(!standing.crouching);
    assert_eq!(standing.feet, mw_wire::wire_feet(FEET));

    // 站立：眼高 1.62 -> 8.02 到 [0, 1, 0] 顶面 y=2.0 为 6.02m > 6.0m（5 格加位置晚到的余量），应拒绝。
    let cmd = dig(TARGET);
    assert!(client
        .submit_command(Mode::Tcp, OpId(1), &cmd)
        .await
        .is_err());
    assert!(matches!(
        client.query_command(Mode::Tcp, OpId(1), &cmd).await?,
        CommandOutcome::NotExecuted(_)
    ));
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(10), POS, None, &blocks, None)
        .await?;
    assert_eq!(view.scene().chunk.get(LocalPos::new(0, 1, 0)), STONE);

    // 下蹲：眼高 1.27 -> 7.67 到 [0, 1, 0] 顶面 y=2.0 为 5.67m <= 6.0m，应成功。
    let crouched = move_to(&client, join.lease, 2, true).await?;
    assert!(crouched.crouching);
    assert_eq!(crouched.feet, mw_wire::wire_feet(FEET));

    let (_, receipt) = client.submit_command(Mode::Tcp, OpId(2), &cmd).await?;
    assert_eq!(receipt.chunk, POS);
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(11), POS, None, &blocks, None)
        .await?;
    assert_eq!(view.scene().chunk.get(LocalPos::new(0, 1, 0)), AIR);

    task.abort();
    Ok(())
}
