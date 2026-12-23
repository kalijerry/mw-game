//! 开服端：从本机连出到中继，每个玩家会话用一个本地套接字转给游戏服务端；
//! 收到打洞通知时也在同一套接字上直接对连玩家。
use crate::join_direct::DirectPeers;
use mw_relay::{encode, Agent, AgentEvent, Message, Refusal};
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// 会话多久收不到服务端的回包就关掉。
const SESSION_IDLE: Duration = Duration::from_secs(90);

type Sessions = Arc<Mutex<HashMap<u32, Arc<UdpSocket>>>>;

/// 服务端按来源地址限连接数和在途请求数。服务端在本机时，让每个会话从不同的回环地址
/// 连过去，免得所有玩家挤同一份额度。系统不让绑就退回默认地址。
pub(crate) fn local_socket(server: SocketAddr, session: u32) -> io::Result<UdpSocket> {
    let socket = match server {
        SocketAddr::V4(v4) if v4.ip().is_loopback() => {
            let n = session % 62_500;
            let ip = Ipv4Addr::new(127, 1, (n / 250) as u8, (n % 250) as u8 + 1);
            UdpSocket::bind((ip, 0)).or_else(|_| UdpSocket::bind("127.0.0.1:0"))?
        }
        SocketAddr::V4(_) => UdpSocket::bind("0.0.0.0:0")?,
        SocketAddr::V6(_) => UdpSocket::bind("[::]:0")?,
    };
    socket.connect(server)?;
    Ok(socket)
}

fn open(
    sessions: &Sessions,
    socket: &UdpSocket,
    relay: SocketAddr,
    server: SocketAddr,
    session: u32,
) -> io::Result<Arc<UdpSocket>> {
    let mut held = sessions.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(local) = held.get(&session) {
        return Ok(local.clone());
    }
    let local = Arc::new(local_socket(server, session)?);
    local.set_read_timeout(Some(SESSION_IDLE))?;
    held.insert(session, local.clone());
    let (back, reader, sessions) = (socket.try_clone()?, local.clone(), sessions.clone());
    thread::spawn(move || {
        let mut buf = vec![0; crate::BUFFER];
        while let Ok(n) = reader.recv(&mut buf) {
            let payload = &buf[..n];
            let _ = back.send_to(&encode(&Message::Data { session, payload }), relay);
        }
        let mut held = sessions.lock().unwrap_or_else(|e| e.into_inner());
        held.remove(&session);
    });
    Ok(local)
}

/// 把 `server` 上的游戏服务端挂到 `relay`，一直运行到出错。每次分到的端口变化时调用
/// `on_port`。
pub fn join(
    relay: SocketAddr,
    server: SocketAddr,
    room: [u8; 16],
    key: String,
    on_port: impl FnMut(u16),
) -> io::Result<()> {
    join_with_options(relay, server, room, key, true, on_port)
}

/// 同 [`join`]，另外可关闭打洞直连响应（`allow_direct = false`），供测试走中继回退。
pub fn join_with_options(
    relay: SocketAddr,
    server: SocketAddr,
    room: [u8; 16],
    key: String,
    allow_direct: bool,
    mut on_port: impl FnMut(u16),
) -> io::Result<()> {
    let bind = if relay.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(bind)?;
    socket.set_read_timeout(Some(Duration::from_millis(200)))?;
    let mut agent = Agent::new(room, key);
    let sessions = Sessions::default();
    let direct = DirectPeers::default();
    let (mut port, mut sent) = (None, None::<Instant>);
    let mut buf = vec![0; crate::BUFFER];
    loop {
        let every = Duration::from_secs(if port.is_some() { 10 } else { 1 });
        if sent.is_none_or(|at| at.elapsed() >= every) {
            let _ = socket.send_to(&agent.tick(), relay);
            sent = Some(Instant::now());
        }
        let Ok((n, from)) = socket.recv_from(&mut buf) else {
            continue;
        };
        if from != relay {
            if allow_direct {
                direct.handle(&socket, server, from, &buf[..n]);
            }
            continue;
        }
        match agent.receive(&buf[..n]) {
            Some(AgentEvent::Send(data)) => {
                let _ = socket.send_to(&data, relay);
            }
            Some(AgentEvent::Registered(got)) => {
                if port.replace(got) != Some(got) {
                    on_port(got);
                }
            }
            Some(AgentEvent::Refused(Refusal::Cookie)) => (port, sent) = (None, None),
            Some(AgentEvent::Refused(Refusal::Key)) => {
                return Err(io::Error::other("中继口令不对"));
            }
            Some(AgentEvent::Refused(Refusal::Full)) => {
                return Err(io::Error::other("中继房间已满或房间码冲突"));
            }
            Some(AgentEvent::Punch { peer }) => {
                if allow_direct {
                    direct.allow(&socket, peer);
                }
            }
            Some(AgentEvent::Forward { session, payload }) => {
                if let Ok(local) = open(&sessions, &socket, relay, server, session) {
                    let _ = local.send(&payload);
                }
            }
            None => {}
        }
    }
}
