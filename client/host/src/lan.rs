//! 把单人世界开放给局域网：在已经跑着的权威服务上多挂一个对外监听。
//!
//! 进来的人按用户名认（[`Offline`]），是普通玩家；只受理局域网和本机来的连接。

use super::{discovery, LocalHost};
use mw_accounts::Offline;
use mw_network::authority::AuthorityService;
use mw_network::{identity::Identity, Mode, Server, Shutdown};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

/// 默认端口，和独立服务端一样，手填地址时可以不写端口。
pub const DEFAULT_PORT: u16 = 28080;

/// 开放时要的设置。
#[derive(Clone, Debug)]
pub struct LanOptions {
    /// 房主给别人看的用户名，别人不能用。
    pub name: String,
    /// 为空表示不要密码。
    pub password: String,
    /// 开放期间让所有人（含房主）用换模式、给物品、传送这类玩法指令。
    pub cheats: bool,
    /// 想用的端口；被占了就换一个。0 由系统选。
    pub port: u16,
    /// 服务器密钥放在哪个目录，同一台机器上固定一个。
    pub identity_dir: PathBuf,
    /// 世界的显示名，局域网列表里用。
    pub world: String,
    /// 本机构建标记，列表里用来认版本。
    pub build: String,
    /// 是否在局域网里广播自己。
    pub announce: bool,
}

/// 正在开放中。
pub(super) struct Lan {
    port: u16,
    stop: Shutdown,
    server: Option<JoinHandle<()>>,
    _beacon: Option<discovery::Beacon>,
}

/// 是不是局域网或本机来的地址。
pub fn is_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_lan(IpAddr::V4(v4)),
            None => {
                let head = v6.segments()[0];
                // fc00::/7 是内网地址，fe80::/10 是本链路地址。
                v6.is_loopback() || head & 0xfe00 == 0xfc00 || head & 0xffc0 == 0xfe80
            }
        },
    }
}

/// 本机在局域网里的地址。只让系统选出口网卡，不发任何数据；没联网时为 `None`。
pub fn lan_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let IpAddr::V4(ip) = socket.local_addr().ok()?.ip() else {
        return None;
    };
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// 这个世界记过的局域网用户名。
pub(super) fn guests(dir: &Path) -> Result<Arc<Offline>, String> {
    let file = dir.join("lan-players.txt");
    Offline::load(file)
        .map(Arc::new)
        .map_err(|e| format!("lan players: {e}"))
}

/// 让认证知道谁正在游戏里。
pub(super) fn watch_online(guests: &Offline, service: &Arc<AuthorityService>) {
    // 弱引用：认证挂在服务自己手里，强引用会让两边都放不掉。
    let service = Arc::downgrade(service);
    guests.set_online(move |player| {
        let roster = service.upgrade().and_then(|s| s.roster().ok());
        roster.is_some_and(|r| r.players.iter().any(|p| p.0 == player))
    });
}

fn bind(
    runtime: &tokio::runtime::Runtime,
    port: u16,
    identity: &Identity,
) -> Result<Server, String> {
    let at = |port| SocketAddr::from(([0, 0, 0, 0], port));
    runtime
        .block_on(async {
            match Server::bind(at(port), Mode::Auto, identity).await {
                Ok(server) => Ok(server),
                Err(_) => Server::bind(at(0), Mode::Auto, identity).await,
            }
        })
        .map_err(|e| format!("{e:#}"))
}

impl LocalHost {
    /// 开放给局域网，返回实际用的端口。已经开着时返回现在的端口，设置不变。
    pub fn open_lan(&mut self, options: &LanOptions) -> Result<u16, String> {
        if let Some(lan) = &self.lan {
            return Ok(lan.port);
        }
        if !Offline::valid_name(&options.name) {
            return Err("invalid name".into());
        }
        let identity =
            Identity::load_or_create(&options.identity_dir).map_err(|e| format!("{e:#}"))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let server = bind(&runtime, options.port, &identity)?
            .with_authority(Arc::clone(&self.service))
            .with_peer_filter(is_lan);
        let port = server.local_addr().port();
        let stop = server.shutdown_handle();
        self.grants
            .rename_host(&options.name)
            .map_err(|e| format!("{e:#}"))?;
        self.guests.open(&options.password, &options.name);
        let server = std::thread::Builder::new()
            .name("mw-lan".into())
            .spawn(move || {
                if let Err(e) = runtime.block_on(server.run()) {
                    eprintln!("mw-local-host: lan server: {e:#}");
                }
            })
            .map_err(|e| {
                self.guests.close();
                e.to_string()
            })?;
        self.grants.set_session_cheats(options.cheats);
        let beacon = options
            .announce
            .then(|| discovery::Beacon::start(port, options))
            .flatten();
        self.lan = Some(Lan {
            port,
            stop,
            server: Some(server),
            _beacon: beacon,
        });
        Ok(port)
    }

    /// 关掉开放：发出去的凭证作废，连着的人断开。没开时什么也不做。
    pub fn close_lan(&mut self) {
        let Some(mut lan) = self.lan.take() else {
            return;
        };
        // 先收回放开的指令、清空临时邀请码并作废凭证，收尾期间发来的操作也不受理。
        self.invites.revoke_all();
        self.grants.set_session_cheats(false);
        self.guests.close();
        lan.stop.trigger();
        if let Some(server) = lan.server.take() {
            if server.join().is_err() {
                eprintln!("mw-local-host: lan server panicked");
            }
        }
    }

    /// 开放中的端口；没开为 `None`。
    pub fn lan_port(&self) -> Option<u16> {
        self.lan.as_ref().map(|lan| lan.port)
    }

    /// 现在在游戏里的局域网玩家的用户名。
    pub fn lan_players(&self) -> Vec<String> {
        let roster = self.service.roster().ok();
        let players = roster.into_iter().flat_map(|r| r.players);
        players
            .filter_map(|p| mw_accounts::Accounts::name_of(&*self.guests, p.0))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::is_lan;

    #[test]
    fn only_private_and_local_sources_are_let_in() {
        for ok in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.9",
            "192.168.1.20",
            "169.254.3.4",
        ] {
            assert!(is_lan(ok.parse().unwrap()), "{ok}");
        }
        for ok in ["::1", "fe80::1", "fd12::5", "::ffff:192.168.1.2"] {
            assert!(is_lan(ok.parse().unwrap()), "{ok}");
        }
        for no in [
            "8.8.8.8",
            "100.64.1.1",
            "172.32.0.1",
            "2001:db8::1",
            "::ffff:1.2.3.4",
        ] {
            assert!(!is_lan(no.parse().unwrap()), "{no}");
        }
    }
}
