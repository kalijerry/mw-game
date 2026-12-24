//! 从 `actor_sync` 拆出：`big_publication`、`reply_budget_cuts_at_whole_batches_with_exact_boundaries`、`oversized_catch_up_is_segmented_over_quic_and_tcp`。

use super::*;

pub(super) fn big_publication() -> Result<(ActorPublication, NameTable, Vec<usize>)> {
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let mut pub_ = ActorPublication::new(&names)?;
    let pose = ActorPose {
        pos_mm: [0; 3],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let mut sizes = Vec::new();
    for batch in 0..BATCHES {
        let deltas: Vec<_> = (0..PER_BATCH)
            .map(|i| {
                ActorDelta::Spawned(mw_runtime::ActorRecord {
                    id: batch * PER_BATCH + i + 1,
                    kind: mw_runtime::Handle(0),
                    pose,
                    residency: Residency::Ephemeral,
                    next_turn_ms: 0,
                })
            })
            .collect();
        let frame = pub_.publish_deltas(&deltas)?.expect("frame");
        assert!(
            frame.len() > 800_000 && frame.len() <= 1 << 20,
            "{}",
            frame.len()
        );
        sizes.push(frame.len());
    }
    Ok((pub_, names, sizes))
}

#[test]
fn reply_budget_cuts_at_whole_batches_with_exact_boundaries() -> Result<()> {
    let (pub_, _, sizes) = big_publication()?;
    let need = |n: usize| 4 + sizes[..n].iter().map(|s| 4 + s).sum::<usize>();
    // 已有名称表（长度 1），所以回复里只有增量帧。
    assert_eq!(
        pub_.updates_within(1, 0, need(2))?.len(),
        2,
        "恰好放得下两批"
    );
    assert_eq!(
        pub_.updates_within(1, 0, need(2) - 1)?.len(),
        1,
        "少一个字节就只剩一批"
    );
    assert_eq!(
        pub_.updates_within(1, 0, need(BATCHES as usize))?.len(),
        BATCHES as usize
    );
    assert_eq!(
        pub_.updates_within(1, 0, 4)?.len(),
        0,
        "预算只够计数时不返回任何批"
    );
    let capped = pub_.updates_within(1, 0, mw_network::sync::MAX_REPLY_BYTES)?;
    let total = 4 + capped.iter().map(|f| 4 + f.len()).sum::<usize>();
    assert!(!capped.is_empty() && capped.len() < BATCHES as usize);
    assert!(total <= mw_network::sync::MAX_REPLY_BYTES);
    // 需要名称表时，名称表帧占预算且必须放得下。
    assert!(pub_.updates_within(0, 0, 8).is_err());
    // 从中间修订号继续：只给后面的批次。
    assert_eq!(pub_.updates_within(1, 4, need(BATCHES as usize))?.len(), 2);
    Ok(())
}

#[tokio::test]
pub(super) async fn oversized_catch_up_is_segmented_over_quic_and_tcp() -> Result<()> {
    let (pub_, names, _) = big_publication()?;
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let trust = Trust::Pinned(id.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    tokio::spawn(server.with_actors(Arc::new(service(pub_))).run());
    for mode in [Mode::Quic, Mode::Tcp] {
        let session = mw_network::Session::new(addr, trust.clone());
        let mut client = ActorClient::new(&names);
        let (mut rounds, mut frames) = (0u64, 0usize);
        while client.revision() < BATCHES {
            let (_, count) =
                mw_network::sync::sync_actors_with(&session, mode, TICKET, &mut client).await?;
            assert!(
                count > 0 && count <= BATCHES as usize,
                "{mode:?}: 单次回复必须被截断"
            );
            frames += count;
            rounds += 1;
            assert!(rounds <= BATCHES, "必须收敛");
        }
        assert!(rounds >= 2, "{mode:?}: 至少分两段");
        assert_eq!(
            frames,
            BATCHES as usize + 1,
            "名称表 1 帧 + 全部增量批次，不重复不遗漏"
        );
        assert_eq!(client.len() as u64, BATCHES * PER_BATCH);
    }
    Ok(())
}
