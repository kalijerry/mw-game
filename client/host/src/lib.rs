//! 本地宿主：在本进程里开一个权威服务，供本机玩家的客户端连接，单人世界用。
//!
//! [`LocalHost`] 独占一份存档：拿着存档锁和房主的票据，管推进线程、自动存档、暂停和退出。
//! 世界规则全在 `mw-network` 的权威服务里，和独立服务端是同一套；客户端仍经 `mw-net` 的
//! 会话收发，不直接碰服务端状态。不认识窗口、画面和玩法界面。
//!
//! 退出顺序固定：断开会话并等它的线程结束，停推进，存档，等权威线程结束，备份，放开存档锁。
//! 正常退出调用 [`LocalHost::close`]；直接丢弃时走同一顺序，只是没有会话和备份，错误写到标准错误。
#![warn(missing_docs)]

mod cheats;
mod create;
mod discovery;
mod lan;
mod ticker;
mod web;
mod world;

pub use cheats::{load_cheats, save_cheats};
pub use create::create;
pub use discovery::{discover, Discovery, Found};
pub use lan::{is_lan, lan_address, LanOptions, DEFAULT_PORT};
/// 在空目录里建一个按种子生成的新世界，返回出生点。开发工具开临时世界用。
pub use mw_network::authority::create_world;
pub use mw_network::authority::NewWorldSpec;
pub use world::{is_hosted, mark_hosted};

use cheats::Switch;
use mw_migrate::SaveLock;
use mw_net::{LocalConfig, NetSession, PackRequirements};
use mw_network::authority::{
    AuthorityConfig, AuthorityGrants, AuthorityService, ServerPacks, OWNER,
};
use mw_network::authority::{DEFAULT_SIM_DISTANCE, DEFAULT_VIEW};
use mw_world::BlockPos;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use ticker::Ticker;

/// 开一个本地世界要的设置。
#[derive(Clone, Debug)]
pub struct HostConfig {
    /// 存档目录，世界要已经建好。
    pub dir: PathBuf,
    /// 房主的显示名。
    pub name: String,
    /// 自动存档间隔，只算没暂停的时间。
    pub autosave: Duration,
    /// 开放范围与模拟距离，玩到一半用 [`LocalHost::set_range`] 改。
    pub range: Range,
    /// 本机网页控制台的端口（0 由系统选）；`None` 不开。
    pub web_port: Option<u16>,
    /// 调用方编进去的玩法包，服务端只装这些；`None` 不限。世界要用名单外的包时打不开。
    pub packs: Option<Vec<String>>,
}

/// 服务端给本机玩家开放多大范围，单位区块。超出服务端上限的按上限算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    /// 水平与上下半径。
    pub view: [u8; 2],
    /// 模拟距离（水平半径），不超过水平半径。
    pub sim: u8,
}

impl Default for Range {
    fn default() -> Self {
        Self {
            view: DEFAULT_VIEW,
            sim: DEFAULT_SIM_DISTANCE,
        }
    }
}

impl Range {
    fn apply(self, grants: &AuthorityGrants) {
        grants.set_owner_view(self.view);
        grants.set_sim_distance(self.sim);
    }
}

impl HostConfig {
    /// 默认设置：名字 `player`，30 秒存一次，范围和独立服务端的默认一样。
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            name: "player".into(),
            autosave: Duration::from_secs(30),
            range: Range::default(),
            web_port: web::port_from_env(),
            packs: None,
        }
    }
}

/// 运行中出的问题，由界面告诉玩家。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// 存档没写成。盘上仍是上一次的，内容会在下一次存档时再写。
    Save(String),
    /// 世界推进出错，已停住不再走。自动存档照常。
    Stopped(String),
    /// 退出备份没做成，存档本身已经写好。
    Backup(String),
    /// 打开世界时放弃了最近一小段进度，坏掉的文件另存在世界目录里。
    Recovered(String),
}

/// 退出时的备份：`stamp` 是备份编号，`keep` 是保留份数（0 不裁剪）。
#[derive(Clone, Copy, Debug)]
pub struct Backup {
    /// 备份编号，同一个世界里不能重复。
    pub stamp: u64,
    /// 最多保留几份。
    pub keep: usize,
}

/// 本进程里的一个单人世界。
pub struct LocalHost {
    dir: PathBuf,
    service: Arc<AuthorityService>,
    /// 和服务端共用的授权表。
    grants: AuthorityGrants,
    /// 玩到一半最近一次要的范围。
    asked: Option<Range>,
    ticket: [u8; 32],
    ticker: Option<Ticker>,
    /// 局域网开放用的认证，关着时谁也进不来。
    guests: Arc<mw_accounts::Offline>,
    lan: Option<lan::Lan>,
    /// 最后才放开。
    _lock: SaveLock,
}

impl LocalHost {
    /// 锁住存档、开服并开始推进。存档已被占用时报错。
    pub fn open(cfg: HostConfig) -> Result<Self, String> {
        Self::open_with_packs(cfg, ServerPacks::default())
    }

    /// 同 [`Self::open`]，本进程的服务端另外装配自定义玩法包。界面侧要能按同一份清单装配。
    pub fn open_with_packs(cfg: HostConfig, packs: ServerPacks) -> Result<Self, String> {
        let lock = SaveLock::acquire(&cfg.dir).map_err(|e| e.to_string())?;
        // 旧布局没有整批提交，服务端也不往里存玩家，进去玩了会丢。
        if mw_migrate::needs_layout_upgrade(&cfg.dir).map_err(|e| format!("{e:?}"))? {
            return Err("world uses the old save layout; open and save it once first".into());
        }
        let meta = mw_save::read_world_meta(&cfg.dir).map_err(|e| e.to_string())?;
        let [x, y, z] = meta.spawn.ok_or("world has no spawn point")?;
        let at = |v: i64| mw_world::from_i64(v).ok_or("spawn point is out of range");
        let (x, y, z) = (at(x)?, at(y)?, at(z)?);
        // 脚下、身体和头上的区块开服就要在，人一进来就能站住。
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y.saturating_add(dy), z).chunk());
        let mut ticket = [0; 32];
        aws_lc_rs::rand::fill(&mut ticket).map_err(|_| "no random source".to_owned())?;
        let guests = lan::guests(&cfg.dir)?;
        let grants = AuthorityGrants::for_host(&ticket, &cfg.name, near.into(), guests.clone())
            .map_err(|e| format!("{e:#}"))?;
        cfg.range.apply(&grants);
        let cheats = load_cheats(&cfg.dir);
        grants.set_host(OWNER, cheats);
        let switch = Switch::new(grants.clone(), cfg.dir.clone(), cheats);
        let mut config = AuthorityConfig::from_saved(&cfg.dir, grants.clone());
        if let Some(ids) = &cfg.packs {
            config.packs.retain(|m| ids.iter().any(|id| id == m.id));
        }
        config.thread_mode = Some(mw_runtime::ThreadMode::Auto);
        config.server_packs = packs;
        config.web = web::setup(cfg.web_port, &cfg.dir);
        let service = AuthorityService::open(config).map_err(|e| format!("{e:#}"))?;
        let ticker = Ticker::start(Arc::clone(&service), cfg.dir.clone(), cfg.autosave, switch)
            .inspect_err(|_| service.close())?;
        for note in service.recovery_notes() {
            ticker.report(Problem::Recovered(note.clone()));
        }
        web::announce(&service);
        lan::watch_online(&guests, &service);
        Ok(Self {
            dir: cfg.dir,
            service,
            grants,
            asked: None,
            ticket,
            ticker: Some(ticker),
            guests,
            lan: None,
            _lock: lock,
        })
    }

    /// 存档目录。
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 网页控制台监听的地址；没开为 `None`。
    pub fn web_addr(&self) -> Option<std::net::SocketAddr> {
        self.service.web_addr()
    }

    /// 世界启用的玩法包，客户端按它装配。
    pub fn requirements(&self) -> &PackRequirements {
        self.service.requirements()
    }

    /// 存档记过、这次没有启用的玩法包，要告诉玩家。
    pub fn dormant_packs(&self) -> &[String] {
        self.service.dormant_packs()
    }

    /// 房主连进来用的配置，交给 [`NetSession::connect_local`]。
    pub fn owner_config(&self) -> LocalConfig {
        LocalConfig {
            service: Arc::clone(&self.service),
            ticket: self.ticket,
            expected_packs: self.requirements().clone(),
        }
    }

    /// 改开放范围和模拟距离，立刻生效。会话之后按新范围要区块；调小后多出来的区块
    /// 在后面收新区块时逐步放掉。第一次交来或视距变了时返回实际开放的水平、上下半径。
    pub fn set_range(&mut self, session: &NetSession, range: Range) -> Option<[u8; 2]> {
        let before = self.asked.replace(range);
        if before != Some(range) {
            range.apply(&self.grants);
        }
        let open = self.grants.view_of(OWNER);
        session.set_open_range(open, self.grants.sim_distance());
        before.is_none_or(|b| b.view != range.view).then_some(open)
    }

    /// 停住或继续。停住时等待正在做的那一拍做完后返回，之后世界不推进、操作不发、在场租约不走。
    pub fn set_paused(&self, session: &NetSession, paused: bool) {
        if paused {
            session.hold(true);
        }
        if let Some(ticker) = &self.ticker {
            ticker.set_paused(paused);
        }
        self.service.set_paused(paused);
        if !paused {
            session.hold(false);
        }
    }

    /// 是否停住。
    pub fn is_paused(&self) -> bool {
        self.service.is_paused()
    }

    /// 立刻存档，写到盘上才返回。暂停时也能用，个别时候会先走一两拍。
    pub fn save(&self) -> Result<(), Problem> {
        self.service
            .save_at_boundary(&self.dir)
            .map_err(|e| Problem::Save(format!("{e:#}")))
    }

    /// 取走上次之后推进和自动存档出的问题。
    pub fn take_problems(&self) -> Vec<Problem> {
        self.ticker.as_ref().map_or_else(Vec::new, Ticker::problems)
    }

    /// 按固定顺序退出，返回途中的问题。存档没写成时不做备份。
    pub fn close(mut self, session: Option<NetSession>, backup: Option<Backup>) -> Vec<Problem> {
        if let Some(session) = session {
            session.close();
        }
        self.shut(backup)
    }

    fn shut(&mut self, backup: Option<Backup>) -> Vec<Problem> {
        let Some(ticker) = self.ticker.take() else {
            return Vec::new();
        };
        // 先让局域网里的人断开，之后的存档里就是他们最后的样子。
        self.close_lan();
        let mut problems = ticker.stop();
        let saved = self.save();
        self.service.close();
        match (saved, backup) {
            (Err(e), _) => problems.push(e),
            (Ok(()), Some(b)) => {
                if let Err(e) = mw_save::backup::create_backup(&self.dir, b.stamp, b.keep) {
                    problems.push(Problem::Backup(e.to_string()));
                }
            }
            (Ok(()), None) => {}
        }
        problems
    }
}

impl Drop for LocalHost {
    fn drop(&mut self) {
        for problem in self.shut(None) {
            eprintln!("mw-local-host: {problem:?}");
        }
    }
}
