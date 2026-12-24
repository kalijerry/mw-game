//! 从 `wire` 拆出：`ready_quic`、`drop_quic`、`seek_quic` 等。

use super::*;

impl Wire {
    /// 已经连着、可以直接用的 QUIC 连接。有别的请求正在建连时不等它。
    pub(in super::super) fn ready_quic(&self) -> Option<quinn::Connection> {
        let mut live = self.live.try_lock().ok()?;
        let l = live.as_mut()?;
        l.usable(Mode::Auto).then(|| {
            l.used = Instant::now();
            l.conn.clone()
        })
    }

    pub(super) async fn drop_quic(&self, dead_id: usize) {
        let mut live = self.live.lock().await;
        if live.as_ref().is_some_and(|l| l.conn.stable_id() == dead_id) {
            live.take();
        }
    }

    /// 正走着 TCP：到时候了就在后台再连一次 QUIC，连上后的请求会自己换过去。
    pub(super) fn seek_quic(&self) {
        if !self.chooser.seek_quic(Instant::now()) {
            return;
        }
        let (live, addr, trust, chooser) = (
            self.live.clone(),
            self.addr,
            self.trust.clone(),
            self.chooser.clone(),
        );
        let mut seeker = self.seeker.lock().unwrap_or_else(|e| e.into_inner());
        while seeker.try_join_next().is_some() {}
        seeker.spawn(async move {
            let Ok(Channel::Quic(conn)) = connect(addr, Mode::Quic, trust).await else {
                return;
            };
            let mut live = live.lock().await;
            if live.as_ref().is_none_or(|l| !l.usable(Mode::Auto)) {
                *live = Some(Live::new(Mode::Auto, conn));
                chooser.quic_ready();
            }
        });
    }

    pub(in super::super) fn has_warm_tcp(&self) -> bool {
        self.lanes.has_conn(0)
    }

    pub(in super::super) fn prefer_tcp(&self) -> bool {
        self.chooser.prefer_tcp(Instant::now())
    }

    pub(in super::super) async fn dial_tcp(&self) -> Result<TcpChannel> {
        match connect(self.addr, Mode::Tcp, self.trust.clone()).await? {
            Channel::Tcp(stream) => Ok(stream),
            Channel::Quic(_) => anyhow::bail!("unexpected QUIC channel"),
        }
    }

    pub(in super::super) async fn channel(&self, mode: Mode, lane: usize) -> Result<Chan> {
        let reusable = !matches!(self.trust, Trust::Inspect);
        let mut live = self.live.lock().await;
        if let Some(l) = live.as_mut() {
            if reusable && l.usable(mode) {
                l.used = Instant::now();
                return Ok(Chan::Quic(l.conn.clone()));
            }
            if let Some(old) = live.take() {
                old.conn.close(quinn::VarInt::from_u32(0), b"idle");
            }
        }
        match connect(self.addr, mode, self.trust.clone()).await? {
            Channel::Quic(conn) => {
                if reusable {
                    *live = Some(Live::new(mode, conn.clone()));
                    if mode == Mode::Auto {
                        self.chooser.quic_ready();
                    }
                }
                Ok(Chan::Quic(conn))
            }
            Channel::Tcp(stream) => Ok(Chan::Tcp(lane, Some(stream))),
        }
    }
}
