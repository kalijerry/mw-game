//! 光束中继与分流镜站点：朝一个方向看最远若干格，第一个挡住视线的若是中继或分流镜就接通。
//!
//! 损耗与余数按 `mw-magic::magic_flower_mana_network`（远射透镜按后续批）。站点不知道别的站点：
//! 宿主把链连起来、把末端接进电网，用 `carry 余数` 记回本段余数。
//!
//! 站点命令：`turn` 换朝向；`store beam_lens_long 1` 装远射透镜；`carry 余数`；`world 编号 方块名…`。
//! 分流镜朝向指的是正面，两路从它的左右两侧射出。

use mw_magic::magic_flower_mana_network_later::{BeamSpec, BEAM_BASIC, BEAM_LONG};
use mw_runtime::sites::power_link::{BeamHop, Conducts, BEAM_AXES};
use mw_runtime::sites::world_link::{Outbox, Stocked, WorldRequest, WorldRequests};
use mw_runtime::sites::{next_second, parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const BEAM_ID: &str = "base:beam_relay_site";
/// 远射透镜物品名。
const LENS: &str = "beam_lens_long";
const LINKS: [&str; 2] = ["base:beam_relay", "base:beam_splitter"];

/// 光束中继的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeamView {
    /// 是不是分流镜。
    pub splitter: bool,
    /// 朝向编号：东、西、上、下、南、北。
    pub dir: u8,
    /// 装没装远射透镜。
    pub lens: bool,
    hop: BeamHop,
    requests: Vec<WorldRequest>,
}

impl Conducts for BeamView {
    fn hop(&self) -> BeamHop {
        self.hop.clone()
    }
}

impl Stocked for BeamView {
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn accepts(&self, item: &str) -> u64 {
        u64::from(item == LENS && !self.lens)
    }
}

impl WorldRequests for BeamView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

/// 一座中继或分流镜。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeamRelay {
    splitter: bool,
    dir: u8,
    lens: bool,
    carry: u64,
    /// 各朝向上接到的格数，0 为没接上。
    hits: [u8; 6],
    out: Outbox,
}

impl BeamRelay {
    fn spec(&self) -> BeamSpec {
        if self.lens {
            BEAM_LONG
        } else {
            BEAM_BASIC
        }
    }

    /// 能量射出的朝向：中继一路，分流镜左右两路。
    fn exits(&self) -> Vec<u8> {
        match (self.splitter, self.dir) {
            (false, d) => vec![d],
            (true, 0 | 1) => vec![4, 5],
            (true, _) => vec![0, 1],
        }
    }

    fn look(&mut self) {
        if !self.out.pending().is_empty() {
            return;
        }
        for d in self.exits() {
            let step = BEAM_AXES[usize::from(d)];
            let cells = (1..=self.spec().max_len as i32)
                .map(|n| step.map(|v| v * n))
                .collect();
            let _ = self.out.read(cells);
        }
    }

    fn seen(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.out.take_read(args)?;
        let first = offsets.first().copied().ok_or("空的读请求")?;
        let dir = BEAM_AXES
            .iter()
            .position(|a| *a == first)
            .ok_or("读请求方向无效")?;
        let hit = names
            .iter()
            .position(|n| n != "base:air")
            .filter(|&i| LINKS.contains(&names[i].as_str()));
        self.hits[dir] = hit.map_or(0, |i| i as u8 + 1);
        Ok(())
    }

    fn turn(&mut self) {
        self.dir = (self.dir + 1) % 6;
        self.hits = [0; 6];
        self.out = Outbox::default();
        self.look();
    }
}

impl Site for BeamRelay {
    const ID: &'static str = BEAM_ID;
    type View = BeamView;

    fn place(args: &[&str]) -> Result<Self, String> {
        let splitter = match args {
            ["relay"] => false,
            ["splitter"] => true,
            _ => return Err("放置要带 relay 或 splitter".into()),
        };
        let mut out = Self {
            splitter,
            dir: 0,
            lens: false,
            carry: 0,
            hits: [0; 6],
            out: Outbox::default(),
        };
        out.look();
        Ok(out)
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("turn", []) => self.turn(),
            ("store", [item, "1"]) if *item == LENS && !self.lens => self.lens = true,
            ("carry", [n]) => {
                let n: u64 = parse(n)?;
                if n >= self.spec().loss_den {
                    return Err("余数超出范围".into());
                }
                self.carry = n;
            }
            ("world", _) => self.seen(args)?,
            _ => return Err("不认识的操作或参数".into()),
        }
        self.carry = self.carry.min(self.spec().loss_den - 1);
        Ok(Vec::new())
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let items = if self.lens { "beam_lens_long*1" } else { "" };
        Ok(format!("items:{items}").into_bytes())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        next_second(now)
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        self.look();
        true
    }

    fn view(&self) -> BeamView {
        let outputs = self
            .exits()
            .into_iter()
            .filter(|&d| self.hits[usize::from(d)] > 0)
            .map(|d| (d, u32::from(self.hits[usize::from(d)])))
            .collect();
        BeamView {
            splitter: self.splitter,
            dir: self.dir,
            lens: self.lens,
            hop: BeamHop {
                loss_den: self.spec().loss_den,
                carry: self.carry,
                outputs,
            },
            requests: self.out.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let flags = u8::from(self.splitter) | u8::from(self.lens) << 1;
        let mut out = vec![1, flags, self.dir, self.carry as u8];
        out.extend(self.hits);
        self.out.encode_into(&mut out);
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "光束中继存档无效";
        let [1, flags @ 0..=3, dir @ 0..=5, carry, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let (hits, mut tail) = rest.split_first_chunk::<6>().ok_or(BAD)?;
        let out = Outbox::decode_from(&mut tail)?;
        let relay = Self {
            splitter: flags & 1 == 1,
            dir: *dir,
            lens: flags & 2 == 2,
            carry: u64::from(*carry),
            hits: *hits,
            out,
        };
        let spec = relay.spec();
        let far = hits.iter().any(|&h| u32::from(h) > spec.max_len);
        if !tail.is_empty() || far || relay.carry >= spec.loss_den {
            return Err(BAD.into());
        }
        Ok(relay)
    }
}
