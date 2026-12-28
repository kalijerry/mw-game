//! 机器动静查询（`MWM1`）：客户端报上看得见的机器主格，取回每台在转、停着还是停工（连原因）和手上那批的节拍，只用于画面。
//!
//! 请求为标记、32 字节票据和若干组三个小端 `i32` 坐标；回复按同样顺序每台
//! [`SIGHT`] 个字节：状态编号（见 [`Motion`](mw_factory_host::Motion)），再是节拍 [`Beat`] 的两个小端 `u16`，
//! 最后三个字节是手上那种料的颜色（全 0 为没有）。
//! 没有授权的区块和没有机器的地方都答停着。

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use crate::cells;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_factory_host::{Beat, Motion, Sight};
use mw_world::BlockPos;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const MOTION_REQUEST: &[u8; 4] = b"MWM1";
/// 一次最多问多少台。连同票据仍在单个请求的长度上限之内。
pub const MAX_MOTIONS: usize = 512;
/// 回复里一台机器的字节数。
pub(super) const SIGHT: usize = 8;
/// 一个坐标的字节数。
const CELL: usize = cells::BYTES;

/// 排进模拟线程的一次查询。
pub(super) struct Query {
    ticket: [u8; 32],
    cells: Vec<[Coord; 3]>,
    reply: oneshot::Sender<Result<Vec<u8>>>,
}

impl Query {
    /// 按玩家当前所在维度读。
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| answer(st, &self.ticket, &self.cells))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

pub(super) fn answer(
    st: &AuthorityState,
    ticket: &[u8; 32],
    cells: &[[Coord; 3]],
) -> Result<Vec<u8>> {
    st.grants
        .authorize_any(ticket)
        .context("machine access denied")?;
    let look = |pos: &[Coord; 3]| {
        let host = st.factory.as_ref()?;
        let chunk = super::command::chunk_of_block(pos);
        st.grants.authorize(ticket, chunk)?;
        Some(host.sight(BlockPos::new(pos[0], pos[1], pos[2])))
    };
    Ok(cells
        .iter()
        .flat_map(|pos| encode(look(pos).unwrap_or_default()))
        .collect())
}

fn encode(sight: Sight) -> [u8; SIGHT] {
    let [a, b] = sight.beat.done.to_le_bytes();
    let [c, d] = sight.beat.tenths.to_le_bytes();
    let [_, r, g, blue] = sight.holds.to_be_bytes();
    [sight.motion as u8, a, b, c, d, r, g, blue]
}

/// 请求全文。超出 [`MAX_MOTIONS`] 的不发。
pub(crate) fn request_bytes(ticket: &[u8; 32], asked: &[[Coord; 3]]) -> Vec<u8> {
    let mut req = MOTION_REQUEST.to_vec();
    req.extend_from_slice(ticket);
    for &cell in asked.iter().take(MAX_MOTIONS) {
        cells::put(&mut req, cell);
    }
    req
}

/// 请求体里的坐标，拒绝超长和半截的坐标。
fn decode_cells(raw: &[u8]) -> Result<Vec<[Coord; 3]>> {
    ensure!(
        raw.len() <= MAX_MOTIONS * CELL && raw.len().is_multiple_of(CELL),
        "bad motion request"
    );
    raw.chunks_exact(CELL).map(cells::only).collect()
}

/// 读回复，台数必须和问的一样。
pub(crate) fn decode_reply(bytes: &[u8], asked: usize) -> Result<Vec<Sight>> {
    ensure!(
        bytes.len() == asked * SIGHT,
        "motion reply has the wrong length"
    );
    let one = |raw: &[u8]| {
        let beat = Beat {
            done: u16::from_le_bytes([raw[1], raw[2]]),
            tenths: u16::from_le_bytes([raw[3], raw[4]]),
        };
        let motion = Motion::from_code(raw[0]).context("unknown machine motion")?;
        let holds = u32::from_be_bytes([0, raw[5], raw[6], raw[7]]);
        Ok(Sight {
            motion,
            beat,
            holds,
        })
    };
    bytes.chunks_exact(SIGHT).map(one).collect()
}

impl AuthorityService {
    pub(crate) async fn respond_motion(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = Vec::new();
        let most = (MAX_MOTIONS * CELL) as u64;
        reader.take(most + 1).read_to_end(&mut raw).await?;
        self.check_player_access(&ticket)?;
        let cells = decode_cells(&raw)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::MotionQuery(Query {
            ticket,
            cells,
            reply,
        }))?;
        rx.await.context("authority stopped")?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_survive_the_wire_and_odd_lengths_are_refused() {
        let cells = vec![[1, -2, 3], [Coord::MIN, 0, Coord::MAX]];
        let req = request_bytes(&[7; 32], &cells);
        assert_eq!(decode_cells(&req[36..]).unwrap(), cells);
        assert!(decode_cells(&req[36..req.len() - 1]).is_err());
        assert!(decode_cells(&vec![0; (MAX_MOTIONS + 1) * CELL]).is_err());
        let many = request_bytes(&[7; 32], &vec![[0; 3]; MAX_MOTIONS + 9]);
        assert_eq!(decode_cells(&many[36..]).unwrap().len(), MAX_MOTIONS);
        assert!(many.len() <= crate::limits::MAX_REQUEST);
    }

    #[test]
    fn replies_must_match_what_was_asked() {
        let sent = Motion::ALL.map(|motion| Sight {
            motion,
            beat: Beat::of(u64::from(motion as u8) * 700, 6_000),
            holds: u32::from(motion as u8) * 0x0012_3456 % 0x0100_0000,
        });
        let raw: Vec<u8> = sent.iter().flat_map(|s| encode(*s)).collect();
        assert_eq!(decode_reply(&raw, sent.len()).unwrap(), sent);
        assert!(decode_reply(&raw[..SIGHT * 2], 3).is_err());
        assert!(decode_reply(&[7, 0, 0, 0, 0, 0, 0, 0], 1).is_err());
    }
}
