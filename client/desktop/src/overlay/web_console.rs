//! 单机的本机网页控制台。设置环境变量 `MW_WEB_CONSOLE_PORT`（0 表示由系统选端口）后，
//! 游戏进程里开一个只监听回环地址的网关，浏览器连 `127.0.0.1` 即可看世界地图。
//!
//! 游戏线程每帧最多把少量区块列的地表写进共享的 [`ColumnStore`]，网关线程只读这份存储，
//! 不碰世界，也不会让世界生成新区块。配对码在启动时打印到标准错误，5 分钟内有效。

#[cfg(feature = "factory")]
mod cameras;
mod orders;
mod provider;

use provider::{load_store, EmptyOverview, Layers, Provider};

use super::map_source::Blocks;
use super::web_pairing::WebConsoleStatus;
use mw_console_gateway::{serve_until, Gateway, MapService, OrderBoard, ServeConfig, Services};
use mw_map_world::ColumnStore;
use mw_mod_waypoints::PlayerView;
use mw_play::VoxelGame;
use mw_world::{ChunkPos, Coord};
use std::collections::BTreeSet;
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DIM: &str = "overworld";
/// 单机玩家在网关里的账户编号。
pub(super) const ACCOUNT: u64 = 1;
/// 每次最多发布的区块列数，避免一帧里读太多方块。
const PER_TICK: usize = 6;
const TICK_EVERY: Duration = Duration::from_millis(100);
const SAVE_EVERY: Duration = Duration::from_secs(30);
const RESCAN_EVERY: Duration = Duration::from_secs(2);
const CODE_TTL_SECS: u64 = 300;

/// 本机网关的游戏线程一侧。
pub struct WebConsole {
    store: Arc<ColumnStore>,
    map: Arc<MapService>,
    layers: Arc<Mutex<Layers>>,
    todo: Vec<(Coord, Coord)>,
    last_tick: Instant,
    last_scan: Option<Instant>,
    stop: Arc<AtomicBool>,
    orders: Arc<orders::Orders>,
    /// 库网下单页的内容。
    board: Arc<OrderBoard>,
    #[cfg(feature = "factory")]
    cameras: cameras::Cameras,
    #[cfg(feature = "factory")]
    named: bool,
    /// 已探索地表的存档位置，单机才有。
    file: Option<PathBuf>,
    dirty: bool,
    last_save: Instant,
    /// 网关实例（供游戏内“重新签发配对码”复用）。
    gateway: Arc<Gateway>,
    addr: std::net::SocketAddr,
    /// 最近签发的 8 位配对码及其签发时刻。
    issued: Option<(String, Instant)>,
}

impl Drop for WebConsole {
    /// 离开这一局时关掉网关，端口随之释放。
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.save();
    }
}

impl WebConsole {
    /// 读环境变量启用。没设置、端口无效或绑定失败时返回 `None`，游戏照常运行。
    pub fn from_env(world: Option<PathBuf>) -> Option<Self> {
        let port: u16 = std::env::var("MW_WEB_CONSOLE_PORT").ok()?.parse().ok()?;
        match Self::start(port, world) {
            Ok(w) => Some(w),
            Err(e) => {
                eprintln!("网页控制台未启动：{e}");
                None
            }
        }
    }

    fn start(port: u16, world: Option<PathBuf>) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let file = world.map(|w| w.join("web_map.bin"));
        let store = Arc::new(load_store(file.as_deref()));
        let layers = Arc::new(Mutex::new(Layers::default()));
        #[cfg(feature = "factory")]
        let cameras = cameras::Cameras::new(ACCOUNT);
        let provider = Arc::new(Provider {
            store: store.clone(),
            layers: layers.clone(),
            #[cfg(feature = "factory")]
            cameras: cameras.board.clone(),
        });
        let map = Arc::new(MapService::new(provider, 8));
        let gateway = Arc::new(Gateway::open(None)?);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let code = gateway
            .issue_code(ACCOUNT, now)
            .map_err(|e| format!("{e:?}"))?;
        eprintln!("网页控制台 http://{addr}/  配对码 {code}（5 分钟内有效，只能用一次）");
        let gw = gateway.clone();
        let (orders, board) = (
            Arc::new(orders::Orders::default()),
            Arc::new(OrderBoard::default()),
        );
        #[cfg(feature = "factory")]
        let cam_hub = Some(cameras.hub.clone());
        #[cfg(not(feature = "factory"))]
        let cam_hub = None;
        let sink = Arc::new(orders::OrderSink {
            orders: orders.clone(),
            account: ACCOUNT,
        });
        let services = Arc::new(Services {
            orders: Some(board.clone()),
            view: Arc::new(EmptyOverview(orders.clone())),
            map: Some(map.clone()),
            commands: Some(sink),
            cameras: cam_hub,
        });
        let (stop, flag) = {
            let s = Arc::new(AtomicBool::new(false));
            (s.clone(), s)
        };
        std::thread::Builder::new()
            .name("web-console".into())
            .spawn(move || {
                let _ = serve_until(listener, gw, services, ServeConfig::default(), flag);
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            store,
            map,
            layers,
            todo: Vec::new(),
            last_tick: Instant::now(),
            last_scan: None,
            stop,
            orders,
            board,
            #[cfg(feature = "factory")]
            cameras,
            #[cfg(feature = "factory")]
            named: false,
            file,
            dirty: false,
            last_save: Instant::now(),
            gateway,
            addr,
            issued: Some((code, Instant::now())),
        })
    }

    /// 读取当前本机网页控制台运行态、监听端口、8 位配对码与过期倒计时。
    pub fn status(&self) -> WebConsoleStatus {
        let running = !self.stop.load(Ordering::Relaxed);
        let (pair_code, expires_in_secs) = self
            .issued
            .as_ref()
            .and_then(|(c, at)| {
                let left = CODE_TTL_SECS.saturating_sub(at.elapsed().as_secs());
                (left > 0).then(|| (Some(c.clone()), left))
            })
            .unwrap_or((None, 0));
        WebConsoleStatus {
            url: format!("http://{}/", self.addr),
            port: self.addr.port(),
            running,
            pair_code,
            expires_in_secs,
        }
    }

    /// 重新签发一枚 8 位一次性配对码（5 分钟有效）并返回刷新后的状态快照。
    pub fn reissue_pair_code(&mut self) -> Option<WebConsoleStatus> {
        let code = self.pair_code()?;
        self.issued = Some((code, Instant::now()));
        Some(self.status())
    }

    /// 再发一个配对码，5 分钟内有效。
    fn pair_code(&self) -> Option<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        self.gateway.issue_code(ACCOUNT, now).ok()
    }

    #[cfg(test)]
    pub(super) fn start_for_test() -> Self {
        Self::start(0, None).expect("start test web console")
    }

    /// 游戏线程每帧调用：执行网页排进来的请求桌订单。
    pub fn run_orders(&self, game: &mut VoxelGame) {
        self.orders.run(game);
        for account in self.board.wanted() {
            #[cfg(feature = "vault")]
            let terminals = game.order_web_views();
            #[cfg(not(feature = "vault"))]
            let terminals = Vec::new();
            self.board.publish(account, terminals);
        }
    }

    /// 刷新网页地图可见领地图层。
    #[cfg(any(test, feature = "claims"))]
    pub(super) fn set_claims(&self, claims: Vec<(Coord, Coord, i32, i32, String)>) {
        if let Ok(mut l) = self.layers.lock() {
            l.claims = claims;
        }
    }

    /// 每帧调用。自己限速：约每 100 毫秒发布几列，每 2 秒重新列一遍已加载区块。
    pub fn tick(&mut self, game: &VoxelGame, waypoints: &PlayerView) {
        if self.last_tick.elapsed() < TICK_EVERY {
            return;
        }
        self.last_tick = Instant::now();
        #[cfg(feature = "factory")]
        {
            if !std::mem::replace(&mut self.named, true) {
                self.cameras.name_blocks(game);
            }
            self.cameras.publish(game);
        }
        if self.last_scan.is_none_or(|t| t.elapsed() >= RESCAN_EVERY) && self.todo.is_empty() {
            self.last_scan = Some(Instant::now());
            let cols: BTreeSet<(Coord, Coord)> = game
                .loaded_chunks()
                .into_iter()
                .map(|ChunkPos { x, z, .. }| (x, z))
                .collect();
            self.todo = cols.into_iter().collect();
            if let Ok(mut l) = self.layers.lock() {
                l.waypoints = waypoints
                    .list()
                    .iter()
                    .map(|w| (w.name.clone(), w.pos[0], w.pos[2]))
                    .collect();
            }
        }
        let near_y = game.player().body.pos.y.floor() as i32;
        let blocks = Blocks::new(game);
        for _ in 0..PER_TICK {
            let Some((cx, cz)) = self.todo.pop() else {
                break;
            };
            if self.store.publish(&blocks, cx, cz, near_y) {
                self.map.invalidate_chunk(DIM, cx, cz);
                self.dirty = true;
            }
        }
        if self.dirty && self.last_save.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }
}

impl WebConsole {
    fn save(&mut self) {
        self.last_save = Instant::now();
        let Some(file) = &self.file else { return };
        if !self.dirty {
            return;
        }
        let tmp = file.with_extension("bin.tmp");
        if let Err(e) =
            std::fs::write(&tmp, self.store.encode()).and_then(|_| std::fs::rename(&tmp, file))
        {
            eprintln!("网页地图存档失败：{e}");
        } else {
            self.dirty = false;
        }
    }
}

#[cfg(test)]
mod tests;
