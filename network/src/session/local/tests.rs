//! 进程内会话与网络会话给出同样的结果：探测、归类后的错误、按请求统计。
use super::*;
use crate::{Mode, Session, Transport};
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::sync::atomic::{AtomicUsize, Ordering};

/// 记下按名称查了几次的注册表。
struct Counted(Registry, AtomicUsize);

impl BlockRegistry for Counted {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.0.def(id)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.1.fetch_add(1, Ordering::Relaxed);
        self.0.lookup(name)
    }
    fn len(&self) -> usize {
        self.0.len()
    }
}

#[tokio::test]
async fn probe_answers_without_a_socket() {
    let session = Session::local(Arc::default());
    assert!(session.is_local());
    for mode in [Mode::Auto, Mode::Quic, Mode::Tcp] {
        assert_eq!(session.probe(mode).await.unwrap(), Transport::Local);
    }
    let counted = session.traffic().take();
    assert_eq!(
        counted.get("probe").map(|t| (t.requests, t.failed)),
        Some((3, 0))
    );
}

#[tokio::test]
async fn errors_carry_the_status_a_remote_client_would_see() {
    let session = Session::local(Arc::default());
    // 没有权威服务时，生物环境请求答“版本不符”，区块同步只答“拒绝”。
    let cases = [
        (
            crate::authority::WILDLIFE_REQUEST,
            RequestError::Incompatible,
        ),
        (crate::sync::REQUEST, RequestError::Rejected),
    ];
    for (tag, want) in cases {
        let Err(error) = session.request(Mode::Auto, tag).await else {
            panic!("{tag:?} 不该成功");
        };
        assert_eq!(RequestError::of(&error), Some(want));
    }
    // 截断的请求也只是这一次失败，会话照常可用。
    assert!(session.request(Mode::Auto, b"PI").await.is_err());
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Local);
}

#[tokio::test]
async fn local_fetch_chunks_shares_scene_without_wire_encoding() {
    use crate::authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient,
    };
    use crate::snapshot::Transfer;
    use mw_save::{ChunkStore, DirStore, WorldMeta};
    use mw_session::PlayerId;
    use mw_world::{Chunk, ChunkPos, LocalPos};

    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("save");
    let origin = ChunkPos::new(0, 0, 0);
    let neighbor = ChunkPos::new(1, 0, 0);
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let dirt = blocks.register(BlockDef::solid("base:dirt", 1)).unwrap();
    let mut store = DirStore::create(&dir, &blocks, WorldMeta::default()).unwrap();
    let mut floor = Chunk::default();
    for x in 0..16u8 {
        for z in 0..16u8 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    store.put(neighbor, &floor);
    floor.set(LocalPos::new(2, 1, 2), dirt);
    store.put(origin, &floor);
    store.flush().unwrap();
    drop(store);

    let ticket = [41; 32];
    let mut grants = AuthorityGrants::new();
    for pos in [origin, neighbor] {
        grants
            .grant(hash_ticket(&ticket), PlayerId(1), 1, pos)
            .unwrap();
    }
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();
    let pub_ = auth.publication(&ticket, origin).unwrap();
    assert!(
        !pub_.is_wire_encoded(),
        "开服后纯本地发布不应提前编码 wire 正文"
    );

    let client = LiveClient::local(auth.clone(), ticket);
    let first = client
        .fetch_chunks(Mode::Auto, &[(origin, None)], &blocks)
        .await
        .unwrap()
        .pop()
        .unwrap()
        .unwrap();
    assert_eq!(first.0, Transfer::Full);
    assert!(
        std::ptr::eq(first.1.scene(), Arc::as_ptr(pub_.scene())),
        "同注册表直传必须直接共享服务端 Arc<Scene>"
    );
    assert!(!pub_.is_wire_encoded(), "本地直传不得触发 wire 编码");
    assert!(
        first.1.scene().chunk.is_condensed(),
        "挂载时收拢，使服务端与客户端共用收拢后的逐格数据"
    );

    // 复查同一发布对象：O(1) 返回 Unchanged，仍不触发 wire 编码。
    let second = client
        .fetch_chunks(Mode::Auto, &[(origin, Some(&first.1))], &blocks)
        .await
        .unwrap()
        .pop()
        .unwrap()
        .unwrap();
    assert_eq!(second.0, Transfer::Unchanged);
    assert!(std::ptr::eq(second.1.scene(), first.1.scene()));
    assert!(!pub_.is_wire_encoded());

    // 未授权区块仍被拒绝。
    let denied = client
        .fetch_chunks(Mode::Auto, &[(ChunkPos::new(9, 0, 9), None)], &blocks)
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(
        RequestError::of(&denied.unwrap_err()),
        Some(RequestError::Rejected)
    );

    // 注册表顺序不同时按名称重映射，且仍不触发 wire 编码。
    let mut reordered = Registry::new();
    let r_dirt = reordered.register(BlockDef::solid("base:dirt", 1)).unwrap();
    let r_stone = reordered
        .register(BlockDef::solid("base:stone", 1))
        .unwrap();
    let remapped = client
        .fetch_chunks(Mode::Auto, &[(origin, None)], &reordered)
        .await
        .unwrap()
        .pop()
        .unwrap()
        .unwrap();
    assert_eq!(
        remapped.1.scene().chunk.get(LocalPos::new(0, 0, 0)),
        r_stone
    );
    assert_eq!(remapped.1.scene().chunk.get(LocalPos::new(2, 1, 2)), r_dirt);
    assert!(!pub_.is_wire_encoded());

    // 对照表要走一遍整张名称表，一批里只算一次，不随块数增加。
    let counted = Counted(reordered, Default::default());
    let mut lookups = Vec::new();
    for n in [1, 4] {
        let wanted = vec![(origin, None); n];
        let got = client.fetch_chunks(Mode::Auto, &wanted, &counted).await;
        assert!(got.unwrap().iter().all(Result::is_ok));
        lookups.push(counted.1.swap(0, Ordering::Relaxed));
    }
    assert!(lookups[0] > 0 && lookups[0] == lookups[1], "{lookups:?}");

    // 本机没有泥土。只取不含泥土的邻块时不必按名称建表。
    let mut missing = Registry::new();
    missing.register(BlockDef::solid("base:stone", 1)).unwrap();
    let missing = Counted(missing, Default::default());
    let neighbor_pub = auth.publication(&ticket, neighbor).unwrap();
    let shared = client
        .fetch_chunks(Mode::Auto, &[(neighbor, None)], &missing)
        .await
        .unwrap()
        .pop()
        .unwrap()
        .unwrap();
    assert_eq!(missing.1.load(Ordering::Relaxed), 0);
    assert!(std::ptr::eq(
        shared.1.scene(),
        Arc::as_ptr(neighbor_pub.scene())
    ));

    // 同批第一块缺泥土仍按原语义报错，建好对照表后第二块仍能共享。
    let mut mixed = client
        .fetch_chunks(Mode::Auto, &[(origin, None), (neighbor, None)], &missing)
        .await
        .unwrap()
        .into_iter();
    let err = mixed.next().unwrap().unwrap_err();
    assert!(
        err.to_string().contains("base:dirt"),
        "unexpected err: {err}"
    );
    let (_, next) = mixed.next().unwrap().unwrap();
    assert!(std::ptr::eq(next.scene(), shared.1.scene()));
    assert!(!neighbor_pub.is_wire_encoded());
    assert_eq!(BlockId(dirt.0), dirt);
}
