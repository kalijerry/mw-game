//! 谐质存储网络系统：终端和端口共用一个系统，端口按坐标连到终端，同一终端的端口共享一张网。
//!
//! 命令同站点宿主：`<操作> x y z 参数…`。`place x y z [种类 参数…]` 的种类取 `terminal`（缺省）、
//! `converter`、`supply`、`import`、`export`、`tank*`、`pipe`、`mirror`、`pump`、`bench`；终端的操作同 [`crate::store`]；端口再有
//! `link 终端x 终端y 终端z`（距离不超过 [`LINK_RANGE`]）与 [`crate::net_port`] 里的设置与 `fill`/`drain`。
//! 端口只在绝对整秒结算，所以结果与推进步长、刷新频率无关；终端拆除时端口自动断开。
//! 全部操作先校验再生效，失败不改状态。

use crate::net_bench::Bench;
use crate::net_link::root;
use crate::net_pipe::{Flow, Pipe, PumpUnit};
use crate::net_port::{receipt, Port, PortKind, Side};
use crate::net_tank::{Tank, TankKind};
use crate::net_view::NetView;
use crate::store::{EssenceStore, STORE_ID};
use mw_runtime::sites::{parse, Site};
use mw_runtime::{BlockPos, Context, Coord, System, Wake};
use std::collections::BTreeMap;
mod step;

/// 谐质存储网络系统。
#[derive(Clone, Debug, Default)]
pub struct EssenceNet {
    pub(crate) terminals: BTreeMap<BlockPos, EssenceStore>,
    pub(crate) ports: BTreeMap<BlockPos, Port>,
    pub(crate) tanks: BTreeMap<BlockPos, Tank>,
    pub(crate) pipes: BTreeMap<BlockPos, Pipe>,
    pub(crate) pumps: BTreeMap<BlockPos, PumpUnit>,
    pub(crate) benches: BTreeMap<BlockPos, Bench>,
    /// 已结算到的整秒时刻。
    pub(crate) settled: u64,
    /// 上一次结算还有谐质在动，或刚收到命令。
    pub(crate) active: bool,
}

fn second(ms: u64) -> u64 {
    ms - ms % 1000
}

impl EssenceNet {
    pub(crate) fn occupied(&self, p: BlockPos) -> bool {
        self.terminals.contains_key(&p)
            || self.ports.contains_key(&p)
            || self.tanks.contains_key(&p)
            || self.pipes.contains_key(&p)
            || self.pumps.contains_key(&p)
            || self.benches.contains_key(&p)
    }

    fn place(&mut self, pos: BlockPos, args: &[&str]) -> Result<(), String> {
        if self.occupied(pos) {
            return Err("此位置已有设备".into());
        }
        match args {
            [] => {
                self.terminals.insert(pos, EssenceStore::place(&[])?);
            }
            ["terminal", rest @ ..] => {
                self.terminals.insert(pos, EssenceStore::place(rest)?);
            }
            ["bench"] => {
                self.benches.insert(pos, Bench::default());
            }
            ["pipe"] => {
                self.pipes.insert(pos, Pipe::default());
            }
            ["mirror"] => {
                self.pipes.insert(pos, Pipe::mirror());
            }
            ["pump"] => {
                self.pumps.insert(pos, PumpUnit::default());
            }
            [k] => {
                if let Some(t) = TankKind::ALL.into_iter().find(|t| t.key() == *k) {
                    self.place_tank(pos, t);
                } else {
                    let kind = PortKind::from_key(k).ok_or("未知设备种类")?;
                    self.ports.insert(pos, Port::new(kind));
                }
            }
            _ => return Err("放置参数不对".into()),
        }
        Ok(())
    }

    fn dismantle(&mut self, pos: BlockPos) -> Result<Vec<u8>, String> {
        if let Some(t) = self.terminals.get(&pos) {
            let receipt = t.clone().dismantle(None)?;
            self.terminals.remove(&pos);
            for p in self.ports.values_mut().filter(|p| p.link == Some(pos)) {
                p.link = None;
            }
            for b in self.benches.values_mut().filter(|b| b.link == Some(pos)) {
                b.link = None;
                b.reset();
            }
            return Ok(receipt);
        }
        if let Some(t) = self.remove_tank(pos) {
            for p in self.ports.values_mut().filter(|p| p.tank == Some(pos)) {
                p.tank = None;
            }
            return Ok(receipt(&t.held));
        }
        if self.pipes.remove(&pos).is_some() || self.pumps.remove(&pos).is_some() {
            return Ok(Vec::new());
        }
        if let Some(b) = self.benches.remove(&pos) {
            for p in self.ports.values_mut().filter(|p| p.tank == Some(pos)) {
                p.tank = None;
            }
            return Ok(b.receipt());
        }
        let port = self.ports.remove(&pos).ok_or("此位置没有设备")?;
        Ok(port.receipt())
    }

    fn run(&mut self, text: &str) -> Result<Vec<u8>, String> {
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        let [op, x, y, z, args @ ..] = words.as_slice() else {
            return Err("需要操作和三个坐标".into());
        };
        let pos = BlockPos::new(parse(x)?, parse(y)?, parse(z)?);
        match *op {
            "crafted" => {
                let [batch] = args else {
                    return Err("答复要带批次号".into());
                };
                let batch = parse(batch)?;
                let bench = self.benches.get_mut(&pos).ok_or("此位置没有工作台")?;
                bench.crafted(batch).map(|()| Vec::new())
            }
            // 祭台的补谐仪式：坐标是祭台，范围内已装了谐质的罐补满。
            "refill" => {
                let [radius] = args else {
                    return Err("补谐要带半径".into());
                };
                self.refill(pos, parse(radius)?);
                Ok(Vec::new())
            }
            "place" => self.place(pos, args).map(|()| Vec::new()),
            "dismantle" => self.dismantle(pos),
            "link" => self.link(pos, args).map(|()| Vec::new()),
            "set" if matches!(args.first(), Some(&("tank" | "bench"))) => {
                self.attach(pos, args[0], &args[1..]).map(|()| Vec::new())
            }
            "set" if args.first() == Some(&"chest") => {
                self.chest(pos, &args[1..]).map(|()| Vec::new())
            }
            _ => {
                if let Some(b) = self.benches.get_mut(&pos) {
                    let mut next = b.clone();
                    next.edit(op, args)?;
                    *b = next;
                    Ok(Vec::new())
                } else if let Some(p) = self.pipes.get_mut(&pos) {
                    p.edit(op, args).map(|()| Vec::new())
                } else if let Some(p) = self.pumps.get_mut(&pos) {
                    p.edit(op, args).map(|()| Vec::new())
                } else if let Some(t) = self.tanks.get_mut(&root(&self.tanks, pos)) {
                    t.edit(op, args)
                } else if let Some(t) = self.terminals.get_mut(&pos) {
                    let mut next = t.clone();
                    let out = next.edit(op, args)?;
                    *t = next;
                    Ok(out)
                } else {
                    let p = self.ports.get_mut(&pos).ok_or("此位置没有设备")?;
                    let mut next = p.clone();
                    let out = next.edit(op, args)?;
                    *p = next;
                    Ok(out)
                }
            }
        }
    }

    /// 半径内（按格取方形）已经装着一种谐质的罐补到满；空罐不知道该装什么，跳过。
    fn refill(&mut self, at: BlockPos, radius: u32) {
        let near = |a: Coord, b: Coord| (a - b).unsigned_abs() <= u64::from(radius);
        for (p, tank) in &mut self.tanks {
            if !(near(p.x, at.x) && near(p.y, at.y) && near(p.z, at.z)) {
                continue;
            }
            let cap = tank.kind.capacity();
            if let Some(held) = tank.held.values_mut().next().filter(|n| **n > 0) {
                *held = cap;
                self.active = true;
            }
        }
    }
}
