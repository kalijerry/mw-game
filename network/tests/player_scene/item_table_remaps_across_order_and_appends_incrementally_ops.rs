//! 从 `player_scene` 拆出：`item_table_remaps_across_order_and_appends_incrementally`、`retry_after_missing_scene_and_silent_udp`。

use super::*;

#[tokio::test]
pub(super) async fn item_table_remaps_across_order_and_appends_incrementally() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    let srv_blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let srv_items = Arc::new(NameTable::from_names(vec![
        "base:copper".into(),
        "base:iron".into(),
    ]));
    let cli_items = vec![
        "base:wood".to_owned(),
        "base:iron".to_owned(),
        "base:copper".to_owned(),
    ];
    let drop_entity = |slot: u32, count: u32| Entity {
        kind: mw_wire::DROP_ENTITY_KIND,
        pos: [100, 200, 300],
        data: mw_wire::encode_drop_payload(mw_wire::DropPayload {
            item_slot: slot,
            count,
        })
        .to_vec(),
    };
    let mut scene = Scene {
        pos: POS,
        revision: 1,
        chunk: Chunk::default(),
        entities: BTreeMap::from([(1, drop_entity(1, 5))]),
        tones: None,
    };
    let current = Arc::new(Mutex::new(Publication::new_with_items(
        scene.clone(),
        srv_blocks.clone(),
        srv_items,
    )?));
    let source = current.clone();
    let service = SyncService::new(
        |_, _| Some((PlayerId(9), 1)),
        move |_, _| Some(source.lock().unwrap().clone()),
    );
    tokio::spawn(server.with_sync(service).run());

    let client = Client::new(addr, Trust::Pinned(id.fingerprint()), [9; 32]);
    let reg = blocks();
    let (_, how, v1) = client
        .fetch_with_items(Mode::Quic, OpId(1), POS, None, &reg, &cli_items)
        .await?;
    assert_eq!(how, Transfer::Full);
    let d1 = v1.scene().entities.get(&1).unwrap();
    assert_eq!(v1.drop_item_name(d1), Some("base:iron"));
    assert_eq!(&d1.data[..4], &1u32.to_le_bytes());

    // 仅追加物品表并新增掉落物，区块名表不重发；客户端按新顺序映射铜锭至槽位 2。
    let srv_blocks2 = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:sand".into(),
    ]));
    let srv_items2 = Arc::new(NameTable::from_names(vec![
        "base:copper".into(),
        "base:iron".into(),
        "base:wood".into(),
    ]));
    scene.revision = 2;
    scene.chunk.set(LocalPos::from_index(1), BlockId(2));
    scene.entities.insert(2, drop_entity(2, 3));
    current
        .lock()
        .unwrap()
        .advance_with_tables(scene.clone(), srv_blocks2.clone(), srv_items2)?;
    let (_, how, v2) = client
        .fetch_with_items(Mode::Tcp, OpId(2), POS, Some(&v1), &reg, &cli_items)
        .await?;
    assert_eq!(how, Transfer::Delta);
    assert_eq!(
        v2.block_table().names(),
        ["base:air", "base:stone", "base:sand"]
    );
    assert_eq!(
        v2.item_table().names(),
        ["base:copper", "base:iron", "base:wood"]
    );
    let d2 = v2.scene().entities.get(&2).unwrap();
    assert_eq!(v2.drop_item_name(d2), Some("base:wood"));
    assert_eq!(&d2.data[..4], &0u32.to_le_bytes());

    // 未知物品必须拒绝，绝不回退为 0 号物品。
    let srv_items3 = Arc::new(NameTable::from_names(vec![
        "base:copper".into(),
        "base:iron".into(),
        "base:wood".into(),
        "base:unregistered".into(),
    ]));
    scene.revision = 3;
    scene.entities.insert(3, drop_entity(3, 1));
    current
        .lock()
        .unwrap()
        .advance_with_tables(scene, srv_blocks2, srv_items3)?;
    assert!(client
        .fetch_with_items(Mode::Tcp, OpId(3), POS, Some(&v2), &reg, &cli_items)
        .await
        .is_err());
    Ok(())
}

#[tokio::test]
pub(super) async fn retry_after_missing_scene_and_silent_udp() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id).await?;
    let addr = server.local_addr();
    let _drop_udp = tokio::net::UdpSocket::bind(addr).await?;
    let reads = AtomicUsize::new(0);
    let value = publication(initial())?;
    let service = SyncService::new(
        |_, _| Some((PlayerId(5), 1)),
        move |_, _| (reads.fetch_add(1, Ordering::SeqCst) > 0).then(|| value.clone()),
    );
    tokio::spawn(server.with_sync(service).run());
    let client = Client::new(addr, Trust::Pinned(id.fingerprint()), [1; 32]);
    let reg = blocks();
    assert!(client
        .fetch(Mode::Tcp, OpId(1), POS, None, &reg)
        .await
        .is_err());
    let (path, how, _) = client.fetch(Mode::Auto, OpId(1), POS, None, &reg).await?;
    assert_eq!((path, how), (Transport::Tcp, Transfer::Full));
    // 去重窗口为 16：第 17 个操作号完成后，最早的 OpId(1) 被淘汰，重发被判过期。
    for i in 2..=17 {
        client.fetch(Mode::Tcp, OpId(i), POS, None, &reg).await?;
    }
    assert!(client
        .fetch(Mode::Tcp, OpId(1), POS, None, &reg)
        .await
        .is_err());
    Ok(())
}
