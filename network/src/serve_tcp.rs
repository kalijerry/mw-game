//! TCP 长连接：一条 TLS 连接上顺序处理多个请求，请求读取与处理各自限时。
use crate::{
    error::RequestError,
    frame::{self, CLOSE, CLOSE_NORMAL, CLOSE_OVERLOAD, CLOSE_SHUTDOWN, PING, PONG, REQ, RESP},
    limiter::{ConnPermit, Limiter},
    limits::MAX_REQUEST,
    serve::{ticket_of, Handlers},
    ALPN,
};
use std::{net::IpAddr, sync::Arc};
use tokio::{net::TcpStream, sync::watch, time::timeout};
use tokio_rustls::TlsAcceptor;

pub(crate) async fn serve_tcp(
    acceptor: TlsAcceptor,
    socket: TcpStream,
    ip: IpAddr,
    handlers: Arc<Handlers>,
    limiter: Arc<Limiter>,
    mut stop: watch::Receiver<bool>,
    _permit: ConnPermit,
) {
    let limits = limiter.limits().clone();
    let Ok(Ok(mut stream)) = timeout(limits.handshake, acceptor.accept(socket)).await else {
        return;
    };
    if stream.get_ref().1.alpn_protocol() != Some(ALPN) {
        return;
    }
    let mut wait = limits.first_request;
    loop {
        // 两次请求之间才响应关机；正在处理的请求总会先答完。
        let header = tokio::select! {
            header = timeout(wait, frame::read_header(&mut stream)) => header,
            _ = stop.changed() => {
                let _ = frame::write(&mut stream, CLOSE, &[CLOSE_SHUTDOWN]).await;
                return;
            }
        };
        let Ok(Ok((kind, len))) = header else { return };
        wait = limits.app_idle;
        match kind {
            PING => {
                if frame::write(&mut stream, PONG, &[]).await.is_err() {
                    return;
                }
            }
            REQ if len <= MAX_REQUEST => {
                let read = timeout(limits.read, frame::read_payload(&mut stream, len)).await;
                let outcome = match read {
                    Ok(Ok(request)) => answer(&request, ip, &handlers, &limiter).await,
                    Ok(Err(_)) => return,
                    Err(_) => Err(RequestError::Timeout),
                };
                let (status, body) = match &outcome {
                    Ok(body) => (RequestError::STATUS_OK, body.as_slice()),
                    Err(error) => (error.status(), &[][..]),
                };
                let mut payload = Vec::with_capacity(1 + body.len());
                payload.push(status);
                payload.extend_from_slice(body);
                let sent = timeout(limits.handle, frame::write(&mut stream, RESP, &payload)).await;
                if !matches!(sent, Ok(Ok(()))) {
                    return;
                }
            }
            // 过大的请求、对端的关闭帧和未知帧都结束连接。
            REQ => {
                let _ = frame::write(&mut stream, CLOSE, &[CLOSE_OVERLOAD]).await;
                return;
            }
            CLOSE => {
                let _ = frame::write(&mut stream, CLOSE, &[CLOSE_NORMAL]).await;
                return;
            }
            _ => return,
        }
    }
}

/// 申请在途名额后处理一个请求，处理完成即释放。TCP 每连接同一时刻只有一个在途请求，
/// 回复写出由连接数上限和写出期限约束。
async fn answer(
    request: &[u8],
    ip: IpAddr,
    handlers: &Handlers,
    limiter: &Arc<Limiter>,
) -> Result<Vec<u8>, RequestError> {
    let Some(_permit) = limiter.request(ip, ticket_of(request)) else {
        return Err(RequestError::Busy);
    };
    let mut cursor = request;
    match timeout(limiter.limits().handle, handlers.reply(&mut cursor)).await {
        Ok(Ok(body)) => Ok(body),
        Ok(Err(error)) => Err(RequestError::of(&error).unwrap_or(RequestError::Rejected)),
        Err(_) => Err(RequestError::Timeout),
    }
}
