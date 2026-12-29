//! 独立服在约 300 ms 往返时延下建造、驾驶、修改、同步并保存十万格铁甲船。
mod large_ship;

use anyhow::{Context, Result};
use large_ship::{grants, shipyard, Client, DECK, DRIVER, HELM, OBSERVER};
use mw_fleet::{BlockUpdate, Catalog, Controls, VehicleAsk};
use mw_network::authority::{
    Aboard, AuthorityCommand, AuthorityConfig, AuthorityService, HelmAsk, PlayerMove, PlayerPose,
};
use mw_network::{identity::Identity, Mode, Server};
use mw_session::OpId;
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MODE: Mode = Mode::Quic;

async fn start(
    dir: &Path,
    access: &Path,
    id: &Identity,
) -> Result<(
    Arc<AuthorityService>,
    std::net::SocketAddr,
    tokio::task::JoinHandle<Result<()>>,
)> {
    let mut cfg = AuthorityConfig::new(dir, grants(access)?);
    cfg.spawn_load_radius = 0;
    // 方块状态包的配方也会用到工场登记的物品。
    let packs = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "blocks",
    ];
    cfg.packs = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| packs.contains(&m.id))
        .collect();
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, MODE, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let task = tokio::spawn(async move {
        server.run().await?;
        Ok(())
    });
    Ok((auth, addr, task))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn armored_ship_sails_and_synchronizes_over_delayed_quic() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("shipyard");
    let access = home.path().join("access.txt");
    let id = Identity::load_or_create(&home.path().join("server-id"))?;
    let (registry, total) = shipyard(&dir).context("造船台存档")?;
    let catalog = Catalog::read(&registry, registry.len(), |_| false);
    let (auth, addr, task) = start(&dir, &access, &id).await.context("打开海试服务端")?;
    let (mut driver, observer) = tokio::try_join!(
        Client::join(addr, &id, DRIVER),
        Client::join(addr, &id, OBSERVER),
    )
    .context("驾驶员和旁观者入场")?;

    let launch = AuthorityCommand::Vehicle {
        op: 0,
        id: 0,
        pos: HELM,
    };
    assert!(observer
        .connection
        .submit_command(MODE, OpId(1), &launch)
        .await
        .is_err());
    let refused = observer
        .connection
        .vehicles()
        .fetch(MODE, &VehicleAsk::default())
        .await
        .context("旁观者查阅发船拒绝结果")?;
    assert!(refused.vehicles.is_empty(), "拒绝出发后地形不应搬进载具");
    assert!(refused
        .told
        .is_some_and(|text| text.contains("这里不许改动")));
    observer.leave().await.context("旁观者离开造船台")?;

    driver
        .connection
        .submit_server_command(MODE, OpId(1), "/gamemode creative")
        .await
        .context("切换驾驶员为创造模式")?;
    driver
        .connection
        .submit_server_command(MODE, OpId(2), "/give plank 1")
        .await
        .context("给驾驶员准备木板")?;
    let timed = Instant::now();
    driver
        .connection
        .submit_command(MODE, OpId(3), &launch)
        .await
        .context("用驾驶座把整艘船从地形归集出来")?;
    eprintln!("归集 {total} 格的命令往返 {:?}", timed.elapsed());
    driver.keep_alive().await.context("发船后续租驾驶员")?;
    let mut observer = Client::join(addr, &id, OBSERVER)
        .await
        .context("发船后旁观者再入场")?;
    let ((pages, first), (other_pages, other)) = tokio::try_join!(
        async {
            driver
                .complete(&registry, &catalog)
                .await
                .context("驾驶员取船体")
        },
        async {
            observer
                .complete(&registry, &catalog)
                .await
                .context("旁观者取船体")
        },
    )?;
    assert!(pages > 1 && other_pages > 1);
    let key = SpaceKey(first.key);
    assert_eq!(first.key, other.key);
    assert_eq!(first.pose, other.pose);
    let initial = driver.spaces.get(key).unwrap().cells();
    assert_eq!(initial.len(), total);
    assert_eq!(observer.spaces.get(key).unwrap().cells(), initial);

    let core = first.core.context("驾驶座不在船上")?;
    let local = [
        core[0] as f32 + 0.5,
        core[1] as f32 + 1.0,
        core[2] as f32 + 0.5,
    ];
    let near = [
        DECK[0] - HELM[0] + core[0],
        DECK[1] - HELM[1] + core[1],
        DECK[2] + core[2],
    ];
    let top = [near[0], near[1] + 1, near[2]];
    let (_, boarded) = driver
        .connection
        .update_presence(
            MODE,
            PlayerMove {
                lease: driver.lease,
                sequence: 2,
                pose: Some(PlayerPose {
                    feet: first.pose.point_out(local.map(f64::from)),
                    aboard: Some(Aboard {
                        space: first.key,
                        feet: local,
                        ..Aboard::default()
                    }),
                    ..PlayerPose::default()
                }),
            },
        )
        .await?;
    assert_eq!(boarded.pose.aboard.map(|a| a.space), Some(first.key));

    assert!(observer.edit(2, first.key, near, false).await.is_err());
    let refused = observer
        .connection
        .vehicles()
        .fetch(MODE, &observer.playback.ask())
        .await
        .context("旁观者查阅甲板改动拒绝结果")?;
    assert!(refused
        .told
        .is_some_and(|text| text.contains("这里不许改动")));
    driver.check_read_only_park(&observer, first.key).await?;
    assert!(driver
        .edit(6, first.key, [core[0], core[1] - 1, core[2] - 60], false)
        .await
        .is_err());

    let mut step = 1;
    let mut final_view = first.clone();
    let mut latency = Duration::ZERO;
    for _ in 0..10 {
        let turns = vec![(
            step,
            Controls {
                throttle: 1.0,
                brake: false,
                manned: true,
                ..Controls::default()
            },
        )];
        let timed = Instant::now();
        let (_, reply) = driver
            .connection
            .vehicles()
            .steer(
                MODE,
                &HelmAsk {
                    key: first.key,
                    upto: step,
                    turns,
                },
            )
            .await?;
        latency = latency.max(timed.elapsed());
        let reply = reply.context("服务器丢了驾驶员")?;
        for _ in 0..12 {
            let clock = Instant::now();
            auth.tick().context("推进海试")?;
            eprintln!("海试推进一刻 {:?}", clock.elapsed());
            tokio::try_join!(driver.keep_alive(), observer.keep_alive()).context("为双端续租")?;
        }
        let ((now, view), (other_now, other)) = tokio::try_join!(
            driver.poll(&registry, &catalog),
            observer.poll(&registry, &catalog),
        )?;
        assert_eq!((now, view.pose), (other_now, other.pose));
        final_view = view;
        step = reply.step + 73;
        if final_view.pose.at[2] < first.pose.at[2] - 1.0 {
            break;
        }
    }
    assert!(
        latency >= Duration::from_millis(290),
        "驾驶回包时延 {latency:?}"
    );
    let sailed = first.pose.at[2] - final_view.pose.at[2];
    assert!(
        sailed > 1.0,
        "外围区块未补齐或船未开动，前进 {sailed:.3} 格"
    );

    for (op, target, put) in [(7, near, true), (8, top, false)] {
        driver
            .edit(op, first.key, target, put)
            .await
            .context("驾驶员在船上挖放")?;
        let ((_, one), (_, two)) = tokio::try_join!(
            driver.poll(&registry, &catalog),
            observer.poll(&registry, &catalog),
        )?;
        for update in [one.blocks, two.blocks] {
            assert!(matches!(update, Some(BlockUpdate::Changes { blocks, .. })
                if blocks.cells.len() == 1 && blocks.cells[0].0 == top));
        }
        let [x, y, z] = top;
        let cell = BlockPos::new(x, y, z);
        let wanted = if put {
            registry.lookup("base:planks").unwrap()
        } else {
            AIR
        };
        assert_eq!(driver.spaces.get(key).unwrap().get(cell), wanted);
        assert_eq!(observer.spaces.get(key).unwrap().get(cell), wanted);
    }
    let expected = driver.spaces.get(key).unwrap().cells();
    assert_eq!(expected, initial);
    assert_eq!(observer.spaces.get(key).unwrap().cells(), expected);
    eprintln!("铁甲船 {total} 格，双端 {pages}/{other_pages} 段，驾驶回包 {latency:?}，前进 {sailed:.3} 格");
    auth.save_at_boundary(&dir).context("保存已开过的铁甲船")?;
    task.abort();
    let _ = task.await;
    drop((auth, driver, observer));
    tokio::time::sleep(Duration::from_millis(300)).await;

    let (auth, addr, task) = start(&dir, &access, &id).await.context("打开海试服务端")?;
    // 先让重启后的服务端从存档恢复车队，再让玩家加入。
    auth.tick()?;
    let mut again = Client::join(addr, &id, DRIVER).await?;
    assert_eq!(again.joined_aboard, Some(key.0));
    let (_, restored) = again
        .complete(&registry, &catalog)
        .await
        .context("重新接收已存档的船")?;
    assert_eq!(restored.key, key.0);
    assert!((restored.pose.at[2] - final_view.pose.at[2]).abs() < 0.1);
    assert_eq!(again.spaces.get(key).unwrap().cells(), expected);
    task.abort();
    Ok(())
}
