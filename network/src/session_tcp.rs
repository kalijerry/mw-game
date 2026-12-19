//! `Session` 的 TCP 通道：两条持久 TLS 连接，小请求（命令、名册、探测）与大回复（区块、
//! 演员）分开走，大回复不会拖慢命令。每条连接同一时刻只有一个请求在途，后来的请求排队。
use crate::{
    error::RequestError,
    frame::{self, CLOSE, CLOSE_OVERLOAD, PING, PONG, REQ, RESP},
    limits::{CLIENT_IDLE, KEEP_ALIVE, MAX_RESPONSE, PONG_WAIT},
    session::Failure,
    REQUEST,
};
use anyhow::{anyhow, Result};
use std::{
    future::Future,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use tokio::{net::TcpStream, sync::Mutex, time::timeout};
use tokio_rustls::client::TlsStream;

type Stream = Box<TlsStream<TcpStream>>;

struct Conn {
    stream: Stream,
    used: Instant,
}

/// 通道编号：`0` 小请求，`1` 大回复。
pub(crate) fn lane_of(query: &[u8]) -> usize {
    let small = query.starts_with(REQUEST)
        || query.starts_with(crate::authority::CMD_REQUEST)
        || query.starts_with(crate::authority::ROSTER_REQUEST);
    usize::from(!small)
}

#[derive(Default)]
pub(crate) struct Lanes {
    conns: [Mutex<Option<Conn>>; 2],
    /// 通道里大概率有一条可用连接。不加锁读取，免得被在途的大回复挡住。
    hint: [AtomicBool; 2],
}

impl Lanes {
    pub(crate) fn has_conn(&self, lane: usize) -> bool {
        self.hint[lane].load(Ordering::Relaxed)
    }

    pub(crate) async fn clear(&self, lane: usize) {
        self.conns[lane].lock().await.take();
        self.hint[lane].store(false, Ordering::Relaxed);
    }

    /// 在通道上发一个请求，返回回复体（状态字节已检查）。通道空着或连接已过期时，
    /// 用 `fresh`（刚建好的连接）或 `dial` 建一条；建连在持有通道锁时进行，所以每条通道同一时刻只建一次。
    /// `keep` 为假时用完即关（`Trust::Inspect`）。
    pub(crate) async fn exchange<F, Fut>(
        &self,
        lane: usize,
        fresh: Option<Stream>,
        keep: bool,
        query: &[u8],
        dial: F,
    ) -> Result<Vec<u8>, Failure>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Stream>>,
    {
        let mut guard = self.conns[lane].lock().await;
        if guard
            .as_ref()
            .is_some_and(|c| c.used.elapsed() >= CLIENT_IDLE)
        {
            guard.take();
        }
        if guard.is_none() {
            let stream = match fresh {
                Some(stream) => stream,
                None => dial().await.map_err(|error| {
                    if RequestError::of(&error) == Some(RequestError::Busy) {
                        Failure::Refused(error)
                    } else {
                        Failure::Final(error)
                    }
                })?,
            };
            *guard = Some(Conn {
                stream,
                used: Instant::now(),
            });
        }
        let conn = guard.as_mut().expect("lane filled above");
        let result = roundtrip(conn, query).await;
        match &result {
            // 带状态码的拒绝说明连接本身完好。
            Ok(_) | Err(Failure::Final(_)) if keep => {
                conn.used = Instant::now();
                self.hint[lane].store(true, Ordering::Relaxed);
            }
            _ => {
                guard.take();
                self.hint[lane].store(false, Ordering::Relaxed);
            }
        }
        result
    }
}

async fn roundtrip(conn: &mut Conn, query: &[u8]) -> Result<Vec<u8>, Failure> {
    let stale = |error: anyhow::Error| Failure::Stale(error);
    if conn.used.elapsed() >= KEEP_ALIVE {
        // 闲置较久的连接先确认还活着，免得请求发进死连接后才发现。
        frame::write(&mut conn.stream, PING, &[])
            .await
            .map_err(|e| stale(e.into()))?;
        let pong = timeout(PONG_WAIT, frame::read_header(&mut conn.stream))
            .await
            .map_err(|_| stale(anyhow!("tcp keepalive timed out")))?
            .map_err(stale)?;
        if pong != (PONG, 0) {
            return Err(stale(anyhow!("unexpected keepalive reply")));
        }
    }
    frame::write(&mut conn.stream, REQ, query)
        .await
        .map_err(|e| stale(e.into()))?;
    let (kind, len) = frame::read_header(&mut conn.stream).await.map_err(stale)?;
    let payload = frame::read_payload(&mut conn.stream, len)
        .await
        .map_err(stale)?;
    match (kind, payload.split_first()) {
        (RESP, Some((&RequestError::STATUS_OK, body))) => Ok(body.to_vec()),
        (RESP, Some((&code, _))) => Err(Failure::Final(RequestError::from_status(code).into())),
        (CLOSE, Some((&CLOSE_OVERLOAD, _))) => Err(Failure::Refused(RequestError::Busy.into())),
        _ => Err(stale(anyhow!("connection closed by server"))),
    }
}

const _: () = assert!(MAX_RESPONSE >= 4 << 20);
