//! 运行时可启停、改参数的弱网模拟控制句柄与双协议本机转发代理。
//!
//! 启用后在同一本机回环端口上同时监听 UDP（QUIC）和 TCP，并转发至真实服务端地址；
//! 参数以原子量保存，转发路径无锁读取。关闭时立即直通，无需断开已有连接。

use super::{udp_live, Line, QUEUE};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    net::{TcpListener, UdpSocket},
    task::JoinSet,
};

/// 弱网模拟配置。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Config {
    /// 是否启用延迟、丢包与限速模拟。
    pub enabled: bool,
    /// 目标线路参数；关闭时不生效。
    pub line: Line,
}

impl Config {
    /// 返回当前实际生效的线路；关闭时返回无损直通线路。
    pub fn effective(&self) -> Line {
        if self.enabled {
            self.line.sanitized()
        } else {
            Line::default()
        }
    }
}

struct ControlInner {
    enabled: AtomicBool,
    rtt_ms: AtomicU32,
    loss_bits: AtomicU64,
    server_up_bits: AtomicU64,
    client_up_bits: AtomicU64,
    down_bytes: AtomicU64,
    dropped: AtomicU64,
}

/// 可跨线程共享、无锁读取的弱网模拟控制句柄。
#[derive(Clone)]
pub struct Control(Arc<ControlInner>);

impl Default for Control {
    fn default() -> Self {
        Self::new(Config::default())
    }
}

impl Control {
    /// 用指定初始配置创建控制句柄。
    pub fn new(cfg: Config) -> Self {
        let line = cfg.line.sanitized();
        Self(Arc::new(ControlInner {
            enabled: AtomicBool::new(cfg.enabled),
            rtt_ms: AtomicU32::new(line.rtt_ms),
            loss_bits: AtomicU64::new(line.loss.to_bits()),
            server_up_bits: AtomicU64::new(line.server_up_mbps.to_bits()),
            client_up_bits: AtomicU64::new(line.client_up_mbps.to_bits()),
            down_bytes: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
        }))
    }

    /// 读取当前配置（含关闭状态下的目标参数，便于界面回显）。
    pub fn get(&self) -> Config {
        Config {
            enabled: self.0.enabled.load(Ordering::Relaxed),
            line: Line {
                rtt_ms: self.0.rtt_ms.load(Ordering::Relaxed),
                loss: f64::from_bits(self.0.loss_bits.load(Ordering::Relaxed)),
                server_up_mbps: f64::from_bits(self.0.server_up_bits.load(Ordering::Relaxed)),
                client_up_mbps: f64::from_bits(self.0.client_up_bits.load(Ordering::Relaxed)),
            },
        }
    }

    /// 更新开关和线路参数，对已经建立的代理连接立即生效。
    pub fn set(&self, cfg: Config) {
        let line = cfg.line.sanitized();
        self.0.rtt_ms.store(line.rtt_ms, Ordering::Relaxed);
        self.0
            .loss_bits
            .store(line.loss.to_bits(), Ordering::Relaxed);
        self.0
            .server_up_bits
            .store(line.server_up_mbps.to_bits(), Ordering::Relaxed);
        self.0
            .client_up_bits
            .store(line.client_up_mbps.to_bits(), Ordering::Relaxed);
        self.0.enabled.store(cfg.enabled, Ordering::Release);
    }

    /// 读取当前生效的线路；未启用时只做一次原子读并返回直通默认值。
    pub fn active_line(&self) -> Line {
        if !self.0.enabled.load(Ordering::Acquire) {
            return Line::default();
        }
        Line {
            rtt_ms: self.0.rtt_ms.load(Ordering::Relaxed),
            loss: f64::from_bits(self.0.loss_bits.load(Ordering::Relaxed)),
            server_up_mbps: f64::from_bits(self.0.server_up_bits.load(Ordering::Relaxed)),
            client_up_mbps: f64::from_bits(self.0.client_up_bits.load(Ordering::Relaxed)),
        }
    }

    /// 当前是否开启弱网模拟。
    pub fn is_enabled(&self) -> bool {
        self.0.enabled.load(Ordering::Acquire)
    }

    /// 经代理转发至客户端的下行字节数。
    pub fn server_bytes(&self) -> u64 {
        self.0.down_bytes.load(Ordering::Relaxed)
    }

    /// 模拟丢包或队列溢出丢弃的数据报/分段计数。
    pub fn dropped(&self) -> u64 {
        self.0.dropped.load(Ordering::Relaxed)
    }

    /// 清零转发与丢弃计数。
    pub fn reset_counters(&self) {
        self.0.down_bytes.store(0, Ordering::Relaxed);
        self.0.dropped.store(0, Ordering::Relaxed);
    }

    pub(super) fn add_down(&self, bytes: u64) {
        self.0.down_bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    pub(super) fn note_dropped(&self) {
        self.0.dropped.fetch_add(1, Ordering::Relaxed);
    }
}

/// 绑在同一本机端口上的 UDP（QUIC）+ TCP 动态转发代理。丢弃即停止转发。
pub struct Relay {
    /// 客户端应当连接的本机地址（UDP 与 TCP 共用同一端口）。
    pub addr: SocketAddr,
    control: Control,
    _tasks: JoinSet<()>,
}

impl Relay {
    /// 在本机回环随机端口上同时启动 UDP 与 TCP 转发代理，指向真实服务端 `server`。
    pub async fn start(server: SocketAddr, control: Control) -> io::Result<Self> {
        let (tcp_listener, udp_socket) = bind_pair().await?;
        let addr = tcp_listener.local_addr()?;
        let mut tasks = JoinSet::new();
        udp_live(Arc::new(udp_socket), server, control.clone(), &mut tasks);
        super::tcp::spawn_live(tcp_listener, server, control.clone(), &mut tasks);
        Ok(Self {
            addr,
            control,
            _tasks: tasks,
        })
    }

    /// 代理监听的本机地址。
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// 共享控制句柄。
    pub fn control(&self) -> Control {
        self.control.clone()
    }

    /// 经代理转发至客户端的下行字节数。
    pub fn server_bytes(&self) -> u64 {
        self.control.server_bytes()
    }
}

/// 尝试将 TCP 与 UDP 绑定到同一个 `127.0.0.1` 端口，使 `RemoteConfig::addr` 无需拆成两个地址。
async fn bind_pair() -> io::Result<(TcpListener, UdpSocket)> {
    let mut last_err = None;
    for _ in 0..16 {
        let tcp = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).await?;
        let port = tcp.local_addr()?.port();
        match UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).await {
            Ok(udp) => return Ok((tcp, udp)),
            Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
                last_err = Some(err);
                drop(tcp);
            }
            Err(err) => return Err(err),
        }
    }
    Err(last_err
        .unwrap_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, "无法分配共用的本机端口")))
}

/// 计算动态链路上的限速排队与发送延迟；关闭时立即返回 `None` 表示直通。
pub(super) fn schedule_delay(
    control: &Control,
    line: Line,
    mbps: f64,
    bytes: usize,
    free_at: &mut tokio::time::Instant,
    now: tokio::time::Instant,
) -> Option<Duration> {
    if mbps.is_finite() && mbps > 0.0 {
        let mut start = (*free_at).max(now);
        if start - now > QUEUE {
            control.note_dropped();
            return None;
        }
        start += super::serialize_duration(bytes, mbps);
        *free_at = start;
        let delay = Duration::from_millis(u64::from(line.rtt_ms.min(super::MAX_RTT_MS))) / 2;
        return Some((start - now) + delay);
    }
    *free_at = now;
    Some(Duration::from_millis(u64::from(line.rtt_ms.min(super::MAX_RTT_MS))) / 2)
}
