//! 调用方持有的连接会话：QUIC 下复用同一条连接，每个请求一条流。
use crate::{
    client::{connect, Channel},
    error::RequestError,
    limits::{CLIENT_IDLE, REQUEST_DEADLINE},
    trust::Trust,
    Mode, Transport,
};
use anyhow::Result;
use std::{
    net::SocketAddr,
    pin::Pin,
    task::{Context, Poll},
    time::Instant,
};
use tokio::{
    io::{AsyncRead, AsyncWriteExt, ReadBuf},
    net::TcpStream,
    sync::Mutex,
    time::timeout,
};
use tokio_rustls::client::TlsStream;

/// 一个服务端的连接会话。由调用方显式持有，没有进程级全局表；丢弃即关闭连接。
///
/// QUIC 下首次请求时建连，之后复用，空闲 60 秒后自动回收。`Trust::Inspect` 与
/// TCP（`mw/1`，一条连接一个请求）每次都重新握手。不同 `Mode` 的请求不共用连接。
pub struct Session {
    addr: SocketAddr,
    trust: Trust,
    live: Mutex<Option<Live>>,
}

struct Live {
    mode: Mode,
    conn: quinn::Connection,
    used: Instant,
}

/// 已通过状态检查的回复体。
pub(crate) enum Reply {
    /// 持有连接句柄，保证回复读完之前连接不会被提前关闭。
    #[allow(dead_code)]
    Quic(quinn::Connection, quinn::RecvStream),
    Tcp(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Reply {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Reply::Quic(_, recv) => Pin::new(recv).poll_read(cx, buf),
            Reply::Tcp(stream) => Pin::new(stream.as_mut()).poll_read(cx, buf),
        }
    }
}

enum Chan {
    Quic(quinn::Connection),
    Tcp(Box<TlsStream<TcpStream>>),
}

impl Session {
    /// 创建尚未连接的会话，首次请求时才建立连接。
    pub fn new(addr: SocketAddr, trust: Trust) -> Self {
        Self {
            addr,
            trust,
            live: Mutex::new(None),
        }
    }

    /// 发出一个请求并读到状态字节。连接层失败且还没收到任何回复字节时，
    /// 在新连接上重发一次同一请求（所有请求都按操作号幂等）。
    pub(crate) async fn request(&self, mode: Mode, query: &[u8]) -> Result<(Transport, Reply)> {
        let mut retried = false;
        loop {
            match timeout(REQUEST_DEADLINE, self.attempt(mode, query)).await {
                Ok(Ok(done)) => return Ok(done),
                Ok(Err((_, true))) if !retried => {
                    retried = true;
                    self.live.lock().await.take();
                }
                Ok(Err((error, _))) => return Err(error),
                Err(_) => {
                    self.live.lock().await.take();
                    return Err(RequestError::Timeout.into());
                }
            }
        }
    }

    /// 失败时附带“连接已坏，可换连接重发”的标记。
    async fn attempt(
        &self,
        mode: Mode,
        query: &[u8],
    ) -> std::result::Result<(Transport, Reply), (anyhow::Error, bool)> {
        match self.channel(mode).await.map_err(|e| (e, false))? {
            Chan::Quic(conn) => {
                let exchange = async {
                    let (mut send, mut recv) = conn.open_bi().await?;
                    send.write_all(query).await?;
                    send.finish()?;
                    let mut status = [0u8; 1];
                    recv.read_exact(&mut status).await?;
                    Ok::<_, anyhow::Error>((status[0], recv))
                };
                match exchange.await {
                    Ok((RequestError::STATUS_OK, recv)) => {
                        Ok((Transport::Quic, Reply::Quic(conn, recv)))
                    }
                    Ok((code, _)) => Err((RequestError::from_status(code).into(), false)),
                    Err(error) => Err((error, true)),
                }
            }
            Chan::Tcp(mut stream) => {
                let sent = async {
                    stream.write_all(query).await?;
                    stream.flush().await
                };
                sent.await.map_err(|e| (e.into(), false))?;
                Ok((Transport::Tcp, Reply::Tcp(stream)))
            }
        }
    }

    async fn channel(&self, mode: Mode) -> Result<Chan> {
        let reusable = !matches!(self.trust, Trust::Inspect);
        let mut live = self.live.lock().await;
        if let Some(l) = live.as_mut() {
            if reusable
                && l.mode == mode
                && l.conn.close_reason().is_none()
                && l.used.elapsed() < CLIENT_IDLE
            {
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
                    *live = Some(Live {
                        mode,
                        conn: conn.clone(),
                        used: Instant::now(),
                    });
                }
                Ok(Chan::Quic(conn))
            }
            Channel::Tcp(stream) => Ok(Chan::Tcp(stream)),
        }
    }
}
