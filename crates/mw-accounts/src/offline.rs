//! 离线认证：只认用户名，给局域网开放用。用户名对应的玩家号存在世界目录里，
//! 同一个名字再来还是原来的背包和位置。它分不清两个用同一名字的人，只能用在信得过的网络上。

use crate::secret::{random, token_digest};
use crate::store::valid_name;
use crate::{Accounts, AuthError, Request, Session};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use std::{fs, io};

/// 离线玩家号的起点，避开账号文件和授权文件里的编号。
pub const FIRST_GUEST: u64 = 2_000_000;
/// 一个世界最多记这么多个用户名。
const MAX_NAMES: usize = 1000;
/// 一分钟里密码错这么多次就先锁住。
const MAX_FAILURES: usize = 10;
const WINDOW: Duration = Duration::from_secs(60);

type Online = Box<dyn Fn(u64) -> bool + Send + Sync>;

#[derive(Default)]
struct State {
    /// 按小写用户名：玩家号与第一次用的写法。
    names: BTreeMap<String, (u64, String)>,
    /// 当前有效的登录凭证摘要，一个玩家最多一张。
    tokens: BTreeMap<[u8; 32], u64>,
    open: bool,
    password: String,
    host: String,
    failures: Vec<Duration>,
}

/// 只认用户名的认证。默认关着，[`Offline::open`] 之后才放人进来。
pub struct Offline {
    path: PathBuf,
    state: Mutex<State>,
    online: Mutex<Option<Online>>,
}

fn load(path: &Path) -> io::Result<BTreeMap<String, (u64, String)>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e),
    };
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "invalid guest file");
    let mut names = BTreeMap::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let (player, name) = line.split_once(' ').ok_or_else(bad)?;
        let player: u64 = player.parse().map_err(|_| bad())?;
        names.insert(name.to_lowercase(), (player, name.to_owned()));
    }
    Ok(names)
}

fn save(path: &Path, names: &BTreeMap<String, (u64, String)>) -> io::Result<()> {
    let mut text = String::new();
    for (player, name) in names.values() {
        let _ = writeln!(text, "{player} {name}");
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

impl Offline {
    /// 读世界里记过的用户名；`path` 不存在时从空表开始。读不懂就拒绝，免得换掉别人的背包。
    pub fn load(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        let state = State {
            names: load(&path)?,
            ..State::default()
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
            online: Mutex::new(None),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 怎样知道一个玩家现在在不在游戏里。在的话，同名的人进不来。
    pub fn set_online(&self, online: impl Fn(u64) -> bool + Send + Sync + 'static) {
        *self.online.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(online));
    }

    /// 开始放人进来。`password` 为空表示不要密码；`host` 是房主的用户名，别人不能用。
    pub fn open(&self, password: &str, host: &str) {
        let mut state = self.state();
        state.open = true;
        state.password = password.to_owned();
        state.host = host.to_lowercase();
        state.failures.clear();
    }

    /// 不再放人进来，已经发出去的凭证全部作废。
    pub fn close(&self) {
        let mut state = self.state();
        state.open = false;
        state.tokens.clear();
    }

    /// 这个用户名能不能用：2 到 16 个字母、数字、汉字、下划线或连字符。
    pub fn valid_name(name: &str) -> bool {
        valid_name(name)
    }

    fn is_online(&self, player: u64) -> bool {
        let online = self.online.lock().unwrap_or_else(|e| e.into_inner());
        online.as_ref().is_some_and(|f| f(player))
    }
}

impl Accounts for Offline {
    /// 注册和登录在这里是一回事；邀请码不看。
    fn authenticate(&self, request: &Request<'_>, now: Duration) -> Result<Session, AuthError> {
        let key = request.name.to_lowercase();
        let known = {
            let mut state = self.state();
            if !state.open {
                return Err(AuthError::Full);
            }
            state.failures.retain(|t| now.saturating_sub(*t) < WINDOW);
            if state.failures.len() >= MAX_FAILURES {
                return Err(AuthError::Locked);
            }
            if !state.password.is_empty() && state.password != request.password {
                state.failures.push(now);
                return Err(AuthError::Credentials);
            }
            if !valid_name(request.name) {
                return Err(AuthError::BadName);
            }
            if key == state.host {
                return Err(AuthError::NameTaken);
            }
            state.names.get(&key).map(|(player, _)| *player)
        };
        // 查在线要问模拟线程，不能拿着锁问。
        if known.is_some_and(|player| self.is_online(player)) {
            return Err(AuthError::NameTaken);
        }
        let token: [u8; 32] = random().ok_or(AuthError::Storage)?;
        let mut state = self.state();
        if !state.open {
            return Err(AuthError::Full);
        }
        let (player, name) = match state.names.get(&key) {
            Some(entry) => entry.clone(),
            None => {
                if state.names.len() >= MAX_NAMES {
                    return Err(AuthError::Full);
                }
                let last = state.names.values().map(|(p, _)| *p).max();
                let entry = (last.map_or(FIRST_GUEST, |p| p + 1), request.name.to_owned());
                let mut names = state.names.clone();
                names.insert(key, entry.clone());
                save(&self.path, &names).map_err(|_| AuthError::Storage)?;
                state.names = names;
                entry
            }
        };
        state.tokens.retain(|_, p| *p != player);
        state.tokens.insert(token_digest(&token), player);
        Ok(Session {
            player,
            name,
            token,
        })
    }

    fn resolve(&self, token_sha256: &[u8; 32]) -> Option<u64> {
        self.state().tokens.get(token_sha256).copied()
    }

    fn is_member(&self, player: u64) -> bool {
        self.state().names.values().any(|(p, _)| *p == player)
    }

    fn members(&self) -> Vec<u64> {
        self.state().names.values().map(|(p, _)| *p).collect()
    }

    fn name_of(&self, player: u64) -> Option<String> {
        let state = self.state();
        let found = state.names.values().find(|(p, _)| *p == player);
        found.map(|(_, name)| name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    fn ask<'a>(name: &'a str, password: &'a str) -> Request<'a> {
        Request {
            kind: Kind::Login,
            name,
            password,
            invite: "",
        }
    }

    #[test]
    fn a_name_keeps_its_player_and_only_one_token_works() {
        let dir = std::env::temp_dir().join(format!("mw-offline-{}", std::process::id()));
        let _ = fs::remove_file(&dir);
        let now = Duration::ZERO;
        let guests = Offline::load(&dir).unwrap();
        assert!(guests.authenticate(&ask("林间", ""), now).is_err());
        guests.open("", "房主");
        let first = guests.authenticate(&ask("林间", ""), now).unwrap();
        let again = guests.authenticate(&ask("林间", ""), now).unwrap();
        assert_eq!((first.player, again.player), (FIRST_GUEST, FIRST_GUEST));
        assert_eq!(guests.resolve(&token_digest(&first.token)), None);
        assert_eq!(
            guests.resolve(&token_digest(&again.token)),
            Some(FIRST_GUEST)
        );
        let taken = guests.authenticate(&ask("房主", ""), now).unwrap_err();
        assert_eq!(taken, AuthError::NameTaken);
        guests.set_online(|player| player == FIRST_GUEST);
        let taken = guests.authenticate(&ask("林间", ""), now).unwrap_err();
        assert_eq!(taken, AuthError::NameTaken);
        guests.close();
        assert_eq!(guests.resolve(&token_digest(&again.token)), None);
        let reloaded = Offline::load(&dir).unwrap();
        assert_eq!(reloaded.name_of(FIRST_GUEST).as_deref(), Some("林间"));
        let _ = fs::remove_file(&dir);
    }

    #[test]
    fn a_world_password_is_checked_and_guessing_locks() {
        let dir = std::env::temp_dir().join(format!("mw-offline-pw-{}", std::process::id()));
        let _ = fs::remove_file(&dir);
        let now = Duration::ZERO;
        let guests = Offline::load(&dir).unwrap();
        guests.open("open-sesame", "房主");
        for _ in 0..MAX_FAILURES {
            let wrong = guests.authenticate(&ask("林间", ""), now).unwrap_err();
            assert_eq!(wrong, AuthError::Credentials);
        }
        let locked = guests.authenticate(&ask("林间", "open-sesame"), now);
        assert_eq!(locked.unwrap_err(), AuthError::Locked);
        assert!(guests
            .authenticate(&ask("林间", "open-sesame"), WINDOW)
            .is_ok());
        let _ = fs::remove_file(&dir);
    }
}
