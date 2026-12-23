//! 局域网里互相找到：开放着的房主每秒广播一条，联机页收着。收不到也能手填地址。

use super::LanOptions;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const PORT: u16 = 28081;
const TAG: &str = "MWLAN1";
const EVERY: Duration = Duration::from_secs(1);
/// 这么久没再听到就从列表里去掉。
const STALE: Duration = Duration::from_secs(4);
const MAX_FOUND: usize = 32;

/// 局域网里听到的一个开放中的世界。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// 连它用的地址。
    pub addr: SocketAddr,
    /// 房主的用户名。
    pub host: String,
    /// 世界的显示名。
    pub world: String,
    /// 房主那边的构建标记。
    pub build: String,
}

fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(48).collect()
}

fn encode(port: u16, options: &LanOptions) -> String {
    let (name, world) = (clean(&options.name), clean(&options.world));
    format!("{TAG}\t{port}\t{name}\t{world}\t{}", clean(&options.build))
}

fn decode(bytes: &[u8], from: SocketAddr) -> Option<Found> {
    let mut fields = std::str::from_utf8(bytes).ok()?.split('\t');
    if fields.next()? != TAG {
        return None;
    }
    let port: u16 = fields.next()?.parse().ok().filter(|p| *p != 0)?;
    super::is_lan(from.ip()).then_some(())?;
    Some(Found {
        addr: SocketAddr::new(from.ip(), port),
        host: clean(fields.next()?),
        world: clean(fields.next()?),
        build: clean(fields.next()?),
    })
}

/// 房主这边的广播线程，丢掉时停。
pub(super) struct Beacon {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Beacon {
    /// 开不了广播套接字（没联网）时返回 `None`。
    pub(super) fn start(port: u16, options: &LanOptions) -> Option<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.set_broadcast(true).ok()?;
        let message = encode(port, options);
        let (stop, stopped) = channel::<()>();
        let thread = std::thread::spawn(move || loop {
            // 发不出去就下一秒再试。
            let _ = socket.send_to(message.as_bytes(), (Ipv4Addr::BROADCAST, PORT));
            if stopped.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout) {
                break;
            }
        });
        Some(Self {
            stop: Some(stop),
            thread: Some(thread),
        })
    }
}

impl Drop for Beacon {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// 收广播的一方。不开线程，由界面每帧取一次。
pub struct Discovery {
    socket: UdpSocket,
    found: Vec<(Found, Instant)>,
}

/// 开始听。端口被占（同一台机器上另一个游戏在听）时返回 `None`。
pub fn discover() -> Option<Discovery> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)).ok()?;
    socket.set_nonblocking(true).ok()?;
    Some(Discovery {
        socket,
        found: Vec::new(),
    })
}

impl Discovery {
    /// 收下到达的广播，返回现在能看到的世界，按先听到的在前。
    pub fn poll(&mut self) -> Vec<Found> {
        let now = Instant::now();
        let mut buffer = [0; 512];
        for _ in 0..64 {
            let Ok((len, from)) = self.socket.recv_from(&mut buffer) else {
                break;
            };
            let Some(world) = decode(&buffer[..len], from) else {
                continue;
            };
            let room = self.found.len() < MAX_FOUND;
            match self.found.iter_mut().find(|(f, _)| f.addr == world.addr) {
                Some(entry) => *entry = (world, now),
                None if room => self.found.push((world, now)),
                None => {}
            }
        }
        self.found
            .retain(|(_, seen)| now.duration_since(*seen) < STALE);
        self.found.iter().map(|(f, _)| f.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beacon_reads_back_and_public_sources_are_ignored() {
        let options = LanOptions {
            name: "林间".into(),
            password: "secret".into(),
            cheats: false,
            port: 0,
            identity_dir: "unused".into(),
            world: "山\t谷".into(),
            build: String::new(),
            announce: true,
        };
        let text = encode(28080, &options);
        assert!(!text.contains("secret"));
        let found = decode(text.as_bytes(), "192.168.1.5:9".parse().unwrap()).unwrap();
        assert_eq!(found.addr, "192.168.1.5:28080".parse().unwrap());
        assert_eq!(
            (found.host.as_str(), found.world.as_str()),
            ("林间", "山谷")
        );
        assert_eq!(decode(text.as_bytes(), "8.8.8.8:9".parse().unwrap()), None);
    }
}
