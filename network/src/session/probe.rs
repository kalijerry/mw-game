//! QUIC 在途请求的存活守卫：没收到回复时定时发 `PING` 双向探测，判死后立即关连接。
use crate::{
    chooser::{Action, Chooser, Liveness},
    error::RequestError,
    REQUEST, RESPONSE,
};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
    time::Instant,
};
use tokio::{
    task::JoinSet,
    time::{sleep_until, Sleep},
};

/// 跟踪一条 QUIC 连接的双向存活；判死时关闭连接并通知 [`Chooser`]。
pub(crate) struct QuicWatch {
    conn: quinn::Connection,
    chooser: Chooser,
    state: Option<(Liveness, Pin<Box<Sleep>>)>,
    probes: JoinSet<bool>,
}

impl QuicWatch {
    pub(super) fn new(conn: quinn::Connection, chooser: Chooser) -> Self {
        Self {
            conn,
            chooser,
            state: None,
            probes: JoinSet::new(),
        }
    }

    /// 立即开始计时，用于等待回复状态字节的阶段。
    pub(super) async fn wait_dead(&mut self) -> anyhow::Error {
        self.arm();
        std::future::poll_fn(|cx| self.poll_dead(cx)).await
    }

    /// 有进展时撤下计时器，避免调用方自己停顿后被误判为断流。
    pub(super) fn reset(&mut self) {
        self.state = None;
        self.probes = JoinSet::new();
    }

    pub(super) fn poll_dead(&mut self, cx: &mut Context<'_>) -> Poll<anyhow::Error> {
        self.arm();
        loop {
            while !self.probes.is_empty() {
                match self.probes.poll_join_next(cx) {
                    Poll::Ready(Some(Ok(true))) => {
                        let now = Instant::now();
                        let Some((liveness, sleep)) = self.state.as_mut() else {
                            unreachable!("armed above");
                        };
                        let next = liveness.saw_pong(now);
                        sleep.as_mut().reset(tokio::time::Instant::from_std(next));
                        self.probes = JoinSet::new();
                        break;
                    }
                    Poll::Ready(Some(_)) => {}
                    Poll::Ready(None) | Poll::Pending => break,
                }
            }
            let Some((liveness, sleep)) = self.state.as_mut() else {
                unreachable!("armed above");
            };
            if sleep.as_mut().poll(cx).is_pending() {
                return Poll::Pending;
            }
            let now = Instant::now();
            match liveness.tick(now) {
                Action::Wait(next) => {
                    sleep.as_mut().reset(tokio::time::Instant::from_std(next));
                }
                Action::Probe(next) => {
                    self.probes.spawn(send_ping(self.conn.clone()));
                    sleep.as_mut().reset(tokio::time::Instant::from_std(next));
                }
                Action::Dead => {
                    self.conn.close(quinn::VarInt::from_u32(0), b"unresponsive");
                    self.chooser.quic_dead(now);
                    return Poll::Ready(anyhow::anyhow!("quic path unresponsive"));
                }
            }
        }
    }

    fn arm(&mut self) {
        if self.state.is_some() {
            return;
        }
        let liveness = Liveness::new(Instant::now());
        let next = tokio::time::Instant::from_std(liveness.next_at());
        self.state = Some((liveness, Box::pin(sleep_until(next))));
    }
}

async fn send_ping(conn: quinn::Connection) -> bool {
    let Ok((mut send, mut recv)) = conn.open_bi().await else {
        return false;
    };
    if send.write_all(REQUEST).await.is_err() || send.finish().is_err() {
        return false;
    }
    // 只有新开探测流收到服务端状态字节，才证明双向通道此刻都通，
    // 不会被旧包重传（单向断流）误导。
    let mut status = [0u8; 1];
    if recv.read_exact(&mut status).await.is_err() {
        return false;
    }
    if status[0] == RequestError::STATUS_OK {
        let mut pong = [0u8; RESPONSE.len()];
        let _ = recv.read_exact(&mut pong).await;
    }
    true
}
