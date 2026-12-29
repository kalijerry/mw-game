//! 无线终端、跨维度中继、制作引擎与常驻票据镜像的二进制存档编解码。

use std::collections::{BTreeMap, BTreeSet};

use mw_runtime::{Reader, Writer};
use mw_vault::access::PlayerId;
use mw_vault::card::{Amount, Card, CardBook, CardKind};
use mw_vault::codec::{decode_card, encode_card, Names};
use mw_vault::engine::Engine;
use mw_vault::job::JobId;
use mw_vault::media::Medium;
use mw_vault::wireless::{AccessPoint, Area, CrossDimRelay};
use mw_vault::wireless_relay::RelayRegistry;
use mw_vault::wireless_terminal::WirelessTerminal;
use mw_vault::Key;
use mw_world::load_tickets::LoadTickets;
use mw_world::BlockPos;

const VERSION: u8 = 1;
pub(crate) const TAIL_MAGIC: [u8; 4] = *b"WL01";

/// 库网运行时无线子系统状态。
#[derive(Default)]
pub(crate) struct WirelessState {
    pub(crate) points: Vec<AccessPoint>,
    pub(crate) xrelays: Vec<CrossDimRelay>,
    pub(crate) terminals: BTreeMap<u64, WirelessTerminal>,
    pub(crate) relays: RelayRegistry,
    pub(crate) cards: BTreeMap<u32, Card>,
    pub(crate) engine: Engine,
    pub(crate) active_jobs: BTreeSet<JobId>,
    pub(crate) order_term: Option<BlockPos>,
    pub(crate) next_order_op: u64,
    /// 只读镜像自宿主 `mw_world::load_tickets::LoadTickets`，不自行实现区块加载器。
    pub(crate) area_tickets: BTreeMap<Area, LoadTickets>,
}

impl WirelessState {
    pub(crate) fn has_data(&self) -> bool {
        !self.points.is_empty()
            || !self.xrelays.is_empty()
            || !self.terminals.is_empty()
            || !self.cards.is_empty()
            || !self.active_jobs.is_empty()
            || !self.area_tickets.is_empty()
            || self.order_term.is_some()
            || self.next_order_op > 0
            || !self.relays.encode().eq(&RelayRegistry::new().encode())
    }

    pub(crate) fn add_card(&mut self, card: Card) -> bool {
        if !self.engine.book.add(card.clone()) {
            return false;
        }
        self.cards.insert(card.id, card);
        true
    }
}

struct KeyNames;

impl Names for KeyNames {
    fn name(&self, _: Medium, key: Key) -> Option<String> {
        Some(format!("k:{key}"))
    }
    fn key(&self, _: Medium, name: &str) -> Option<Key> {
        name.strip_prefix("k:")?.parse::<Key>().ok()
    }
}

pub(crate) fn encode_wireless(st: &WirelessState) -> Result<Vec<u8>, String> {
    let mut w = Writer::new();
    w.u32(u32::from(VERSION));
    w.u32(st.points.len() as u32);
    for p in &st.points {
        w.u32(p.net)
            .u32(p.area)
            .coords(p.at)
            .u32(u32::from(p.boosters))
            .u32(u32::from(p.online));
    }
    w.u32(st.xrelays.len() as u32);
    for x in &st.xrelays {
        w.u32(x.net)
            .u32(x.from_area)
            .u32(x.to_area)
            .coords(x.from_at)
            .coords(x.to_at)
            .u32(u32::from(x.boosters))
            .u32(x.loss_bps)
            .u32(u32::from(x.online))
            .u32(x.authorized.len() as u32);
        for &who in &x.authorized {
            w.u64(who);
        }
    }
    w.u32(st.terminals.len() as u32);
    for (&id, term) in &st.terminals {
        w.u64(id).bytes(&term.encode());
    }
    w.bytes(&st.relays.encode());
    w.u32(st.cards.len() as u32);
    for card in st.cards.values() {
        w.bytes(&encode_card(card, &KeyNames)?);
    }
    w.bytes(&st.engine.save(&KeyNames)?);
    w.u32(st.active_jobs.len() as u32);
    for &job in &st.active_jobs {
        w.u64(job);
    }
    match st.order_term {
        Some(pos) => w.u32(1).pos(pos),
        None => w.u32(0),
    };
    w.u64(st.next_order_op);
    w.u32(st.area_tickets.len() as u32);
    for (&area, tickets) in &st.area_tickets {
        w.u32(area).bytes(&tickets.encode());
    }
    Ok(w.finish())
}

pub(crate) fn decode_wireless(bytes: &[u8]) -> Result<WirelessState, String> {
    let mut r = Reader::new(bytes);
    if r.u32()? != u32::from(VERSION) {
        return Err("库网无线存档版本不支持".into());
    }
    let mut st = WirelessState::default();
    for _ in 0..r.u32()? {
        let net = r.u32()?;
        let area = r.u32()?;
        let at = r.coords()?;
        let boosters = u8::try_from(r.u32()?).map_err(|_| "无线增程件数非法")?;
        let online = r.u32()? != 0;
        st.points.push(AccessPoint {
            net,
            area,
            at,
            boosters,
            online,
        });
    }
    for _ in 0..r.u32()? {
        let net = r.u32()?;
        let from_area = r.u32()?;
        let to_area = r.u32()?;
        let from_at = r.coords()?;
        let to_at = r.coords()?;
        let boosters = u8::try_from(r.u32()?).map_err(|_| "中继增程件数非法")?;
        let loss_bps = r.u32()?;
        let online = r.u32()? != 0;
        let mut authorized: BTreeSet<PlayerId> = BTreeSet::new();
        for _ in 0..r.u32()? {
            authorized.insert(r.u64()?);
        }
        st.xrelays.push(CrossDimRelay {
            net,
            from_area,
            to_area,
            from_at,
            to_at,
            boosters,
            loss_bps,
            authorized,
            online,
        });
    }
    for _ in 0..r.u32()? {
        let id = r.u64()?;
        let term = WirelessTerminal::decode(r.bytes()?)?;
        st.terminals.insert(id, term);
    }
    st.relays = RelayRegistry::decode(r.bytes()?)?;
    let mut book = CardBook::new();
    for _ in 0..r.u32()? {
        let card = decode_card(r.bytes()?, &KeyNames)?;
        if !book.add(card.clone()) {
            return Err("无线工艺卡数据重复或非法".into());
        }
        st.cards.insert(card.id, card);
    }
    st.engine = Engine::load(book, r.bytes()?, &KeyNames)?;
    for _ in 0..r.u32()? {
        st.active_jobs.insert(r.u64()?);
    }
    st.order_term = match r.u32()? {
        0 => None,
        1 => Some(r.pos()?),
        _ => return Err("无线订单终端标志非法".into()),
    };
    st.next_order_op = r.u64()?;
    for _ in 0..r.u32()? {
        let area = r.u32()?;
        let tickets = LoadTickets::decode(r.bytes()?).map_err(|e| e.to_string())?;
        st.area_tickets.insert(area, tickets);
    }
    if !r.is_empty() {
        return Err("库网无线存档存在多余字节".into());
    }
    Ok(st)
}

pub(crate) fn make_assembly_card(
    id: u32,
    in_key: Key,
    in_qty: u64,
    out_key: Key,
    out_qty: u64,
    duration_ms: u64,
) -> Card {
    Card {
        id,
        kind: CardKind::Assembly,
        priority: 0,
        inputs: vec![Amount::item(in_key, in_qty)],
        outputs: vec![Amount::item(out_key, out_qty)],
        duration_ms,
        machine: None,
        maybe: Vec::new(),
    }
}
