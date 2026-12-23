//! 远端玩家位姿主动推送流：QUIC 复用现有双向流，TCP 独占一条长连接，进程内直读通道。
use super::wire::{Chan, Wire};
use crate::{
    authority::{PushReceiver, MAX_PUSH_FRAME},
    error::RequestError,
    frame::{self, CLOSE, REQ, RESP},
    limits::REQUEST_DEADLINE,
    traffic::Traffic,
    Mode,
};
use anyhow::{anyhow, ensure, Context, Result};
use std::sync::Arc;
use tokio::{net::TcpStream, time::timeout};
use tokio_rustls::client::TlsStream;

type TcpStreamBox = Box<TlsStream<TcpStream>>;

/// 服务端主动推送远端玩家位姿的只读流；丢弃即关闭订阅。
pub enum PlayerPushStream {
    /// QUIC 双向流（持有连接句柄防止提前回收）。
    Quic {
        #[allow(dead_code)]
        conn: quinn::Connection,
        recv: quinn::RecvStream,
        traffic: Arc<Traffic>,
    },
    /// TCP 持久 TLS 连接，专用于接收 `RESP` 推送帧。
    Tcp {
        stream: TcpStreamBox,
        traffic: Arc<Traffic>,
    },
    /// 进程内权威服务推送通道。
    Local {
        rx: PushReceiver,
        sent_initial: bool,
        traffic: Arc<Traffic>,
    },
}

impl PlayerPushStream {
    pub(super) fn local(rx: PushReceiver, traffic: Arc<Traffic>) -> Self {
        Self::Local {
            rx,
            sent_initial: false,
            traffic,
        }
    }

    /// 读取下一条 `mw_wire::Presence` 帧字节；对端正常结束返回 `Ok(None)`。
    pub async fn next_frame(&mut self) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Quic { recv, traffic, .. } => {
                let mut len_buf = [0u8; 4];
                match recv.read_exact(&mut len_buf).await {
                    Ok(()) => {}
                    Err(quinn::ReadExactError::FinishedEarly(_)) => return Ok(None),
                    Err(e) => return Err(e.into()),
                }
                let len = u32::from_le_bytes(len_buf) as usize;
                ensure!(
                    len > 0 && len <= MAX_PUSH_FRAME,
                    "invalid push frame length"
                );
                let mut buf = vec![0u8; len];
                recv.read_exact(&mut buf).await?;
                traffic.received_bytes("players_push", (4 + len) as u64);
                Ok(Some(buf))
            }
            Self::Tcp { stream, traffic } => {
                let (kind, len) = match frame::read_header(stream).await {
                    Ok(header) => header,
                    Err(_) => return Ok(None),
                };
                if kind == CLOSE {
                    let _ = frame::read_payload(stream, len).await;
                    return Ok(None);
                }
                ensure!(kind == RESP, "unexpected push frame type");
                let payload = frame::read_payload(stream, len).await?;
                let (&status, body) = payload.split_first().context("empty push reply frame")?;
                ensure!(
                    status == RequestError::STATUS_OK,
                    "{}",
                    RequestError::from_status(status)
                );
                ensure!(
                    !body.is_empty() && body.len() <= MAX_PUSH_FRAME,
                    "invalid push frame length"
                );
                traffic.received_bytes("players_push", (5 + len) as u64);
                Ok(Some(body.to_vec()))
            }
            Self::Local {
                rx,
                sent_initial,
                traffic,
            } => loop {
                let frame = if !*sent_initial {
                    *sent_initial = true;
                    rx.borrow_and_update().1.clone()
                } else {
                    if rx.changed().await.is_err() {
                        return Ok(None);
                    }
                    rx.borrow_and_update().1.clone()
                };
                if let Some(frame) = frame {
                    traffic.received_bytes("players_push", frame.len() as u64);
                    return Ok(Some(frame.to_vec()));
                }
            },
        }
    }
}

impl Wire {
    /// 建立远端玩家位姿主动推送流。QUIC 复用现有连接；TCP 独立建连以免阻塞任何 RPC 通道。
    pub(super) async fn subscribe_players(
        &self,
        mode: Mode,
        query: &[u8],
        traffic: Arc<Traffic>,
    ) -> Result<PlayerPushStream> {
        let ready = if mode == Mode::Auto {
            self.ready_quic()
        } else {
            None
        };
        let chan = match ready {
            _ if mode == Mode::Tcp => Chan::Tcp(0, None),
            Some(conn) => Chan::Quic(conn),
            None if mode == Mode::Auto && (self.has_warm_tcp() || self.prefer_tcp()) => {
                Chan::Tcp(0, None)
            }
            None => self.channel(mode, 0).await?,
        };
        match chan {
            Chan::Quic(conn) => {
                let (mut send, mut recv) = conn.open_bi().await?;
                send.write_all(query).await?;
                send.finish()?;
                let mut status = [0u8; 1];
                timeout(REQUEST_DEADLINE, recv.read_exact(&mut status))
                    .await
                    .context("push subscribe timed out")??;
                ensure!(
                    status[0] == RequestError::STATUS_OK,
                    "{}",
                    RequestError::from_status(status[0])
                );
                Ok(PlayerPushStream::Quic {
                    conn,
                    recv,
                    traffic,
                })
            }
            Chan::Tcp(_, fresh) => {
                let mut stream = match fresh {
                    Some(stream) => stream,
                    None => self.dial_tcp().await?,
                };
                timeout(REQUEST_DEADLINE, async {
                    frame::write(&mut stream, REQ, query).await?;
                    let (kind, len) = frame::read_header(&mut stream).await?;
                    ensure!(kind == RESP, "unexpected push subscribe reply");
                    let payload = frame::read_payload(&mut stream, len).await?;
                    let (&status, _) = payload
                        .split_first()
                        .ok_or_else(|| anyhow!("empty push subscribe reply"))?;
                    ensure!(
                        status == RequestError::STATUS_OK,
                        "{}",
                        RequestError::from_status(status)
                    );
                    Ok::<_, anyhow::Error>(())
                })
                .await
                .context("push subscribe timed out")??;
                Ok(PlayerPushStream::Tcp { stream, traffic })
            }
        }
    }
}
