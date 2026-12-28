//! 会动的结构（`MWY1`）：客户端先取附近大环的清单，再按编号取没见过的那几座的方块。
//!
//! 请求为标记、32 字节票据、一个小端 `u32`（全一取清单，其余是环的编号）和一个小端 `u64`（手里那份的
//! 修订，没有为 0）。大环和熔星炉是远处
//! 也看得见的东西，回玩家 [`SIGHT`] 格内的全部，不按区块授权范围裁。清单带服务端此刻的游戏时间，客户端照它算角度，大家看到的才一样。
//! 清单：`时间 u64 · 环数 u32 · 每座 [编号 u32 · 修订 u64 · 摆放与转动（长度 u32 + mw_space_walk::encode_ring）] ·
//! 熔炉数 u32 · 每座 [控制器 3×Coord · 朝向 u8] · 双塔数 u32 · 每座 [原点 3×Coord]`。方块的编码见 [`DeckPatch`]。

mod patch;

use mw_coord::Coord;
pub use patch::{DeckChange, DeckPatch};

use super::command::chunk_of_block;
use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{anyhow, ensure, Context, Result};
use mw_save::{Reader, Writer};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const DECKS_REQUEST: &[u8; 4] = b"MWY1";
/// 一次回复的字节上限。一座铺满的环约几十 KB。
pub const MAX_DECK_BYTES: usize = 4 << 20;
/// 请求里表示要清单的编号；环的编号到不了这么大。
const LIST: u32 = u32::MAX;
/// 清单里最多几座环、几座熔炉。
const MAX_DECKS: usize = 256;
/// 水平多少格以内的环和熔星炉下发给玩家。客户端画到雾满为止，这里要比雾远。
const SIGHT: f64 = 4096.0;

/// 清单里的一座环。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckRing {
    /// 编号，当前维度内唯一。
    pub key: u32,
    /// 方块的修订，变了就该再取。
    pub revision: u64,
    /// 摆放和转动（`mw_space_walk::decode_ring`）；属于熔星炉的还带着控制器位置
    /// （`mw_forge_ring::decode_owner`）。
    pub note: Vec<u8>,
}

/// 附近的大环、成形的熔星炉和双塔天桥。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckList {
    /// 服务端此刻的游戏时间，毫秒。
    pub now_ms: u64,
    /// 每座环。
    pub rings: Vec<DeckRing>,
    /// 成形熔星炉的控制器位置，和朝向在 `Facing::ALL` 里的序号。
    pub forges: Vec<([Coord; 3], u8)>,
    /// 本维度双塔天桥的建造原点，供客户端在区块未载入时照蓝图画轮廓。
    pub towers: Vec<[Coord; 3]>,
}

impl DeckList {
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.now_ms).u32(self.rings.len() as u32);
        for ring in &self.rings {
            w.u32(ring.key).u64(ring.revision).bytes(&ring.note);
        }
        w.u32(self.forges.len() as u32);
        for (at, facing) in &self.forges {
            w.coords(*at).u8(*facing);
        }
        w.u32(self.towers.len() as u32);
        for &at in &self.towers {
            w.coords(at);
        }
        w.finish()
    }

    /// 解码，拒绝超量、截断、未知朝向和多余字节。
    pub(super) fn decode(bytes: &[u8]) -> Result<Self> {
        let bad = |e: String| anyhow!("deck list: {e}");
        let mut r = Reader::new(bytes);
        let mut out = Self {
            now_ms: r.u64().map_err(bad)?,
            ..Self::default()
        };
        let count = r.u32().map_err(bad)? as usize;
        ensure!(count <= MAX_DECKS, "too many rings");
        for _ in 0..count {
            out.rings.push(DeckRing {
                key: r.u32().map_err(bad)?,
                revision: r.u64().map_err(bad)?,
                note: r.bytes().map_err(bad)?.to_vec(),
            });
        }
        let count = r.u32().map_err(bad)? as usize;
        ensure!(count <= MAX_DECKS, "too many forges");
        for _ in 0..count {
            let at = r.coords().map_err(bad)?;
            let facing = r.u8().map_err(bad)?;
            ensure!(facing < 4, "bad facing");
            out.forges.push((at, facing));
        }
        let count = r.u32().map_err(bad)? as usize;
        ensure!(count <= MAX_DECKS, "too many towers");
        for _ in 0..count {
            out.towers.push(r.coords().map_err(bad)?);
        }
        ensure!(r.is_empty(), "trailing deck bytes");
        Ok(out)
    }
}

fn list(st: &AuthorityState, ticket: &[u8; 32]) -> DeckList {
    let allowed = |at: [Coord; 3]| st.grants.authorize(ticket, chunk_of_block(&at)).is_some();
    let feet = (st.grants.authorize_any(ticket)).and_then(|(p, _)| st.player_feet(p));
    let block = |at: [f64; 3]| at.map(|v| v.floor() as Coord);
    let seen = |at: [f64; 3]| {
        let far = feet.map(|f| (at[0] - f[0]).hypot(at[2] - f[2]));
        allowed(block(at)) || far.is_some_and(|d| d <= SIGHT)
    };
    // 太多时留离玩家近的。
    let mut rings: Vec<_> = (st.decks.rings())
        .filter(|(key, at, ..)| {
            let near = feet.and_then(|f| st.decks.near_rim(*key, f));
            seen(*at) || near.is_some_and(|p| allowed(block(p)))
        })
        .collect();
    if let Some(f) = feet.filter(|_| rings.len() > MAX_DECKS) {
        rings.sort_by(|a, b| {
            let d = |at: [f64; 3]| (at[0] - f[0]).hypot(at[2] - f[2]);
            d(a.1).total_cmp(&d(b.1))
        });
    }
    let forges = st.decks.forges().iter().filter_map(|f| {
        let facing = mw_forge_ring::Facing::ALL
            .iter()
            .position(|x| *x == f.facing)?;
        let at = [f.controller.x, f.controller.y, f.controller.z];
        Some((at, facing as u8))
    });
    DeckList {
        now_ms: st.world.now_ms(),
        rings: (rings.into_iter())
            .map(|(key, _, revision, note)| DeckRing {
                key,
                revision,
                note,
            })
            .take(MAX_DECKS)
            .collect(),
        forges: forges
            .filter(|(at, _)| seen(at.map(|v| v as f64)))
            .take(MAX_DECKS)
            .collect(),
        // 远景轮廓专门在区块没载入时绘制，不能按当前订阅区块过滤。
        towers: st
            .decks
            .towers()
            .iter()
            .map(|p| [p.x, p.y, p.z])
            .take(MAX_DECKS)
            .collect(),
    }
}

fn answer(st: &mut AuthorityState, ticket: &[u8; 32], key: Option<(u32, u64)>) -> Result<Vec<u8>> {
    let Some((key, since)) = key else {
        return Ok(list(st, ticket).encode());
    };
    ensure!(
        list(st, ticket).rings.iter().any(|r| r.key == key),
        "ring access denied"
    );
    let bytes = patch::encode(
        st.dim
            .decks
            .ring_patch(key, since, &st.catalog.block_names)?,
        &st.catalog.block_names,
    );
    ensure!(bytes.len() <= MAX_DECK_BYTES, "ring is too large to send");
    Ok(bytes)
}

/// 排进模拟线程的一次查询。
pub(super) struct Query {
    ticket: [u8; 32],
    key: Option<(u32, u64)>,
    reply: oneshot::Sender<Result<Vec<u8>>>,
}

impl Query {
    /// 按玩家当前所在维度读。
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| answer(st, &self.ticket, self.key))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

impl AuthorityService {
    pub(crate) async fn respond_decks(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let key = reader.read_u32_le().await?;
        let since = reader.read_u64_le().await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::DecksQuery(Query {
            ticket,
            key: (key != LIST).then_some((key, since)),
            reply,
        }))?;
        rx.await.context("authority stopped")?
    }
}

/// 请求体：标记、票据、编号、手里那份的修订。
pub(super) fn request_bytes(ticket: &[u8; 32], key: Option<(u32, u64)>) -> Vec<u8> {
    let mut req = DECKS_REQUEST.to_vec();
    req.extend_from_slice(ticket);
    let (key, since) = key.unwrap_or((LIST, 0));
    req.extend_from_slice(&key.to_le_bytes());
    req.extend_from_slice(&since.to_le_bytes());
    req
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deck_list_round_trips_towers_and_rejects_trailing_bytes() {
        let list = DeckList {
            now_ms: 1234,
            rings: Vec::new(),
            forges: vec![([8, 70, 58], 1)],
            towers: vec![[0, 64, 0], [10_000_000_000, 64, -10_000_000_000]],
        };
        let mut bytes = list.encode();
        assert_eq!(DeckList::decode(&bytes).unwrap(), list);
        bytes.push(0);
        assert!(DeckList::decode(&bytes).is_err());
    }
}
