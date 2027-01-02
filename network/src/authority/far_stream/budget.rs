//! 以玩家为单位的滚动一秒配额。两条传输、换维和重连都不能重置窗口。
use mw_session::PlayerId;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 远景订阅上限。独立于常规区块配额，不占近景的生成线程。
#[derive(Clone, Copy, Debug)]
pub struct StreamLimits {
    /// 以权威脚点为中心的最大水平距离，检查整块。
    pub radius: u32,
    /// 单玩家同时在途请求数。
    pub in_flight: usize,
    /// 滚动一秒内允许的压缩载荷字节数。
    pub bytes_per_second: usize,
    /// 同一秒内最多受理多少次订阅，包括未变化轮询。
    pub requests_per_second: usize,
}

impl Default for StreamLimits {
    fn default() -> Self {
        Self {
            radius: 8192,
            in_flight: 2,
            bytes_per_second: 512 * 1024,
            requests_per_second: 48,
        }
    }
}

const SECOND: Duration = Duration::from_secs(1);
const MAX_PLAYERS: usize = 2048;
const GLOBAL: usize = 4;

#[derive(Default)]
struct Rate {
    active: usize,
    requests: VecDeque<Instant>,
    sent: VecDeque<(Instant, usize)>,
    bytes: usize,
}

impl Rate {
    fn age(&mut self, now: Instant) {
        while self
            .requests
            .front()
            .is_some_and(|at| now.duration_since(*at) >= SECOND)
        {
            self.requests.pop_front();
        }
        while self
            .sent
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) >= SECOND)
        {
            self.bytes -= self.sent.pop_front().unwrap().1;
        }
    }
}

#[derive(Default)]
struct State {
    players: BTreeMap<PlayerId, Rate>,
    active: usize,
}

pub(super) struct Budget {
    pub limits: StreamLimits,
    state: Mutex<State>,
}

pub(super) struct Permit {
    budget: Arc<Budget>,
    player: PlayerId,
    generating: bool,
}

impl Budget {
    pub fn new(limits: StreamLimits) -> Arc<Self> {
        Arc::new(Self {
            limits,
            state: Mutex::default(),
        })
    }

    pub fn enter(self: &Arc<Self>, player: PlayerId) -> Result<Permit, u16> {
        self.reserve(player, true)
    }

    pub fn reserve(self: &Arc<Self>, player: PlayerId, generating: bool) -> Result<Permit, u16> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if generating && state.active >= GLOBAL {
            return Err(100);
        }
        let now = Instant::now();
        if state.players.len() >= MAX_PLAYERS && !state.players.contains_key(&player) {
            state.players.retain(|_, r| {
                r.age(now);
                r.active != 0 || !r.requests.is_empty() || r.bytes != 0
            });
            if state.players.len() >= MAX_PLAYERS {
                return Err(1000);
            }
        }
        let r = state.players.entry(player).or_default();
        r.age(now);
        if r.active >= self.limits.in_flight {
            return Err(100);
        }
        if r.bytes >= self.limits.bytes_per_second
            || r.requests.len() >= self.limits.requests_per_second.min(256)
        {
            return Err(1000);
        }
        r.active += 1;
        r.requests.push_back(now);
        state.active += usize::from(generating);
        Ok(Permit {
            budget: self.clone(),
            player,
            generating,
        })
    }
}

impl Permit {
    pub fn charge(&self, bytes: usize) -> bool {
        let mut state = self.budget.state.lock().unwrap_or_else(|e| e.into_inner());
        let rate = state.players.get_mut(&self.player).unwrap();
        let now = Instant::now();
        rate.age(now);
        if bytes
            > self
                .budget
                .limits
                .bytes_per_second
                .saturating_sub(rate.bytes)
        {
            return false;
        }
        rate.bytes += bytes;
        rate.sent.push_back((now, bytes));
        true
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut state = self.budget.state.lock().unwrap_or_else(|e| e.into_inner());
        state.players.get_mut(&self.player).unwrap().active -= 1;
        state.active -= usize::from(self.generating);
    }
}
