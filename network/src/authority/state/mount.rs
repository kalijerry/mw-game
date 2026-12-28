//! 只有模拟线程能安装地形。未落盘的编辑及出生区块不能被淘汰。
use super::*;
use crate::authority::service::terrain::Work;
use crate::authority::OWNER;
use crate::RequestError;
use mw_world::Chunk;
mod ensure_resident_many;

const BASE_RESIDENT: usize = 4096;
const MAX_RESIDENT_HARD: usize = 65_536;
/// 驻留数超过上限时，每收一块最多多收掉几块。
const SHRINK_STEP: usize = 4;
/// 区域边长（区块），与 `mw_save` 一致。
const REGION_SIZE: Coord = 8;
/// 已提示损坏区域记录上限，防止长跑服务无限增长。
const MAX_REPORTED_UNREADABLE: usize = 256;

/// 有界去重集合：超出上限时弹出最早的一项。
struct BoundedSeen<T> {
    set: BTreeSet<T>,
    order: std::collections::VecDeque<T>,
}

impl<T> Default for BoundedSeen<T> {
    fn default() -> Self {
        Self {
            set: BTreeSet::new(),
            order: std::collections::VecDeque::new(),
        }
    }
}

impl<T: Ord + Clone> BoundedSeen<T> {
    fn insert(&mut self, value: T) -> bool {
        if !self.set.insert(value.clone()) {
            return false;
        }
        if self.order.len() >= MAX_REPORTED_UNREADABLE {
            if let Some(old) = self.order.pop_front() {
                self.set.remove(&old);
            }
        }
        self.order.push_back(value);
        true
    }
}

/// 已提示过的不可读存档区域，避免客户端重试时刷屏。
#[derive(Default)]
pub(super) struct UnreadableReport {
    logged: BoundedSeen<(String, [Coord; 3])>,
    told: BoundedSeen<(PlayerId, String, [Coord; 3])>,
}

pub(in crate::authority) struct Mount {
    pub work: Work,
    pub loaded: Result<Chunk>,
}

impl Mount {
    pub(in crate::authority) fn apply(self, st: &mut AuthorityState) {
        let pos = self.work.pos;
        let dim = self.work.dim.clone();
        let needed = self.work.needed(&st.grants);
        let result = if needed {
            self.loaded
                .and_then(|chunk| st.in_dim(&dim, |st| st.install(pos, chunk))?)
        } else {
            Err(RequestError::Rejected.into())
        };
        let unreadable = result.as_ref().err().and_then(|e| {
            let code = RequestError::of(e).unwrap_or(RequestError::TerrainUnreadable);
            (needed && code == RequestError::TerrainUnreadable).then(|| format!("{e:#}"))
        });
        let mut tell_players = Vec::new();
        self.work.finish(|w| {
            let authorized = st.grants.authorize(&w.ticket, pos).is_some();
            let res = if !authorized {
                Err(RequestError::Rejected.into())
            } else {
                match &result {
                    Ok(()) => Ok(()),
                    Err(e) => Err(RequestError::of(e)
                        .unwrap_or(RequestError::TerrainUnreadable)
                        .into()),
                }
            };
            if unreadable.is_some() && authorized {
                tell_players.push(w.player);
            }
            let _ = w.result.send(res);
        });
        if let Some(err) = unreadable {
            st.report_unreadable_chunk(&dim, pos, &err, &tell_players);
        }
    }
}

impl AuthorityState {
    /// 存档区域无法读取时记录服务端日志，并向受影响的在线玩家去重提示一次。
    pub(super) fn report_unreadable_chunk(
        &mut self,
        dim: &mw_worldgen::dimension::DimensionId,
        pos: ChunkPos,
        err: &str,
        players: &[PlayerId],
    ) {
        let region = [pos.x, pos.y, pos.z].map(|v| v.div_euclid(REGION_SIZE));
        let dim_key = dim.as_str().to_owned();
        let msg = if dim.is_main() {
            format!(
                "{}（区域 {}.{}.{}，区块 {}, {}, {}）：{err}",
                crate::UNREADABLE_NOTICE,
                region[0],
                region[1],
                region[2],
                pos.x,
                pos.y,
                pos.z
            )
        } else {
            format!(
                "{}（维度 {} 区域 {}.{}.{}，区块 {}, {}, {}）：{err}",
                crate::UNREADABLE_NOTICE,
                dim_key,
                region[0],
                region[1],
                region[2],
                pos.x,
                pos.y,
                pos.z
            )
        };
        if self
            .storage
            .unreadable
            .logged
            .insert((dim_key.clone(), region))
        {
            eprintln!("mw-network: {msg}");
        }
        let mut notified = false;
        if players.is_empty() {
            if self
                .storage
                .unreadable
                .told
                .insert((PlayerId(0), dim_key, region))
            {
                let _ = self.online.chat.system_notice(msg);
                notified = true;
            }
        } else {
            for &player in players {
                if self
                    .storage
                    .unreadable
                    .told
                    .insert((player, dim_key.clone(), region))
                {
                    let _ = self.online.chat.tell(player, msg.clone());
                    notified = true;
                }
            }
        }
        if notified {
            crate::authority::news::tell_all(self);
        }
    }

    /// 区块还没驻留就从该维度的区块来源载入并安装。重放日志时补载未驻留的区块。
    pub(in crate::authority) fn ensure_resident(&mut self, pos: ChunkPos) -> Result<()> {
        if self.is_resident(pos) {
            return Ok(());
        }
        let loader = self
            .route
            .loaders
            .get(&self.route.cur_dim)
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "no chunk source for dimension {}",
                    self.route.cur_dim.as_str()
                )
            })?;
        self.install(pos, loader.load(pos)?)
    }

    /// 当前维度是否配置了按需加载的区块来源（区域模式）。
    pub(in crate::authority) fn has_chunk_loader(&self) -> bool {
        self.route.loaders.contains_key(&self.route.cur_dim)
    }

    /// 区块此刻是否常驻。
    pub(in crate::authority) fn is_resident(&self, pos: ChunkPos) -> bool {
        self.publications.read().unwrap().contains_key(&pos)
    }
}
