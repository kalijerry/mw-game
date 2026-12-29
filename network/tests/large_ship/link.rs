//! 双端验收共用的 QUIC 客户端：走正式载具同步与播放。
use super::super::MODE;
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_fleet::{Catalog, DeckEdit, Fleet, Playback, Tune};
use mw_network::authority::{AuthorityCommand, LiveClient, PlayerMove, VehicleView};
use mw_network::{identity::Identity, netsim, trust::Trust, Transport};
use mw_session::OpId;
use mw_space_store::{SpaceKey, Spaces};
use mw_world::{BlockRegistry, Registry};
use std::{sync::Arc, time::Duration};
use tokio::task::JoinHandle;

pub(crate) struct Client {
    pub(crate) connection: Arc<LiveClient>,
    pub(crate) lease: u64,
    pub(crate) joined_aboard: Option<u32>,
    fleet: Fleet,
    pub(crate) playback: Playback,
    pub(crate) spaces: Spaces,
    _link: netsim::Proxy,
    keep: JoinHandle<()>,
}

impl Drop for Client {
    fn drop(&mut self) {
        self.keep.abort();
    }
}

impl Client {
    pub(crate) async fn join(
        addr: std::net::SocketAddr,
        id: &Identity,
        ticket: [u8; 32],
    ) -> Result<Self> {
        let link = netsim::udp(
            addr,
            netsim::Line {
                rtt_ms: 300,
                ..Default::default()
            },
        )
        .await?;
        let connection = Arc::new(LiveClient::new(
            link.addr,
            Trust::Pinned(id.fingerprint()),
            ticket,
        ));
        let (transport, init) = connection
            .update_presence(MODE, PlayerMove::default())
            .await?;
        assert_eq!(transport, Transport::Quic);
        let (_, landed) = connection
            .update_presence(
                MODE,
                PlayerMove {
                    lease: init.lease,
                    sequence: 1,
                    pose: Some(init.pose),
                },
            )
            .await?;
        eprintln!(
            "入场脚点 {:?}，附着空间 {:?}，首报回执 {:?}",
            landed.pose.feet,
            landed.pose.aboard.map(|a| a.space),
            landed.why,
        );
        let lease = init.lease;
        let keep_connection = Arc::clone(&connection);
        let keep = tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if keep_alive(&keep_connection, lease).await.is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            connection,
            lease,
            joined_aboard: landed.pose.aboard.map(|a| a.space),
            playback: Playback::default(),
            fleet: Fleet::new(Tune::default()),
            spaces: Spaces::new(),
            _link: link,
            keep,
        })
    }

    pub(crate) async fn poll(
        &mut self,
        reg: &Registry,
        catalog: &Catalog,
    ) -> Result<(u64, VehicleView)> {
        let frame = self
            .connection
            .vehicles()
            .fetch(MODE, &self.playback.ask())
            .await?;
        let found = frame.vehicles.first().context("没有收到铁甲船")?.clone();
        self.playback.take(
            &mut self.fleet,
            &mut self.spaces,
            catalog,
            &frame,
            &|name| reg.lookup(name),
        );
        Ok((frame.now_ms, found))
    }

    pub(crate) async fn complete(
        &mut self,
        reg: &Registry,
        catalog: &Catalog,
    ) -> Result<(usize, VehicleView)> {
        for pages in 1..=20 {
            let (_, view) = self
                .poll(reg, catalog)
                .await
                .with_context(|| format!("取第 {pages} 段"))?;
            if self.spaces.get(SpaceKey(view.key)).is_some() {
                return Ok((pages, view));
            }
        }
        anyhow::bail!("未收到整船的所有段")
    }

    pub(crate) async fn leave(self) -> Result<()> {
        self.keep.abort();
        self.connection
            .update_presence(
                MODE,
                PlayerMove {
                    lease: self.lease,
                    sequence: 2,
                    pose: None,
                },
            )
            .await?;
        Ok(())
    }

    pub(crate) async fn check_read_only_park(&self, observer: &Self, id: u32) -> Result<()> {
        let action = |op| AuthorityCommand::Vehicle {
            op,
            id,
            pos: super::HELM,
        };
        self.connection
            .submit_command(MODE, OpId(4), &action(2))
            .await?;
        assert!(observer
            .connection
            .submit_command(MODE, OpId(3), &action(3))
            .await
            .is_err());
        let refused = observer
            .connection
            .vehicles()
            .fetch(MODE, &observer.playback.ask())
            .await?;
        // 停车只看有写权的区块。出生块以外不交给落地检查。
        assert!(refused
            .told
            .is_some_and(|text| text.contains("周围还没加载")));
        self.connection
            .submit_command(MODE, OpId(5), &action(1))
            .await?;
        Ok(())
    }

    pub(crate) async fn keep_alive(&self) -> Result<()> {
        keep_alive(&self.connection, self.lease).await
    }

    pub(crate) async fn edit(&self, op: u64, space: u32, pos: [Coord; 3], put: bool) -> Result<()> {
        let cmd = AuthorityCommand::Deck(DeckEdit {
            space,
            pos,
            face: 2,
            put: put.then_some((0, 0)),
        });
        self.connection.submit_command(MODE, OpId(op), &cmd).await?;
        Ok(())
    }
}

async fn keep_alive(connection: &LiveClient, lease: u64) -> Result<()> {
    connection
        .update_presence(
            MODE,
            PlayerMove {
                lease,
                sequence: PlayerMove::KEEPALIVE,
                pose: None,
            },
        )
        .await?;
    Ok(())
}
