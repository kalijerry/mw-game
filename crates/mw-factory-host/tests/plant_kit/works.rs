//! 照图纸搭好的一座厂：供料、读出口、开墙洞、存盘再读回来。

use super::cases::Case;
use crate::hall_kit::Hall;
use crate::print_hall::{cells, raise, TERMINAL};
use mw_factory_host::HallView;
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_save::DirStore;
use mw_world::{BlockAccess, BlockId, BlockPos, World, AIR};
use std::collections::BTreeMap;
use std::mem::take;
use std::sync::atomic::{AtomicU32, Ordering};

/// 全部出口里的货；流体按毫升。
pub type Shipped = BTreeMap<(bool, u32), u32>;

pub struct Works {
    pub hall: Hall,
    case: &'static Case,
    ins: Vec<BlockPos>,
    fills: Vec<BlockPos>,
    outs: Vec<BlockPos>,
    drains: Vec<BlockPos>,
    /// 还没送进厂的固体料。
    goods: Vec<(&'static str, u32)>,
    /// 还没送进厂的流体。
    fluids: Vec<(&'static str, u32)>,
}

impl Works {
    /// 搭好，等到除了缺料什么都不缺。
    pub fn open(case: &'static Case) -> Self {
        let (hall, ins, outs) = raise(case.print);
        let mut works = Self {
            hall,
            case,
            ins,
            fills: cells(case.print, "port_fluid_in"),
            outs,
            drains: cells(case.print, "port_fluid_out"),
            goods: Vec::new(),
            fluids: Vec::new(),
        };
        // 洁净度不再往上涨才算准备好，良率才是满的。
        let mut last = None;
        for _ in 0..60 {
            let view = works.view();
            let ready = matches!(view.stall, Some(Stall::Input(_)));
            if ready && (view.required == 0 || last == Some(view.cleanliness)) {
                return works;
            }
            last = Some(view.cleanliness);
            works.hall.run(10_000);
        }
        panic!("{} 等不到开工：{:?}", case.print, works.view());
    }

    pub fn view(&self) -> HallView {
        self.hall.state.plant_view(TERMINAL).unwrap()
    }

    /// 把各进料口、进液口补满，从 `goods`、`fluids` 里扣。
    fn top_up(&mut self, goods: &mut [(&str, u32)], fluids: &mut [(&str, u32)]) {
        for (&at, (key, left)) in self.ins.iter().zip(goods.iter_mut()) {
            let (item, some) = (self.hall.item(key), (*left).min(16));
            let load = |m: &mut Machine| m.input.insert(item, some);
            *left -= self.hall.state.industry.with_machine(at, load).unwrap();
        }
        for (&at, (key, left)) in self.fills.iter().zip(fluids.iter_mut()) {
            let fluid = self.hall.state.industry.shop.fluid_id(key).unwrap();
            // 罐里放得下多少灌多少，进液口只收得下一部分时会照实报。
            let some = (*left).min(2_000);
            let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, some);
            if let Some(Ok(taken)) = self.hall.state.industry.with_machine(at, fill) {
                *left -= taken;
            }
        }
    }

    /// 跑这么久，每秒把还没送完的料往口里补。
    pub fn run(&mut self, ms: u64) {
        for _ in 0..ms / 1_000 {
            let (mut goods, mut fluids) = (take(&mut self.goods), take(&mut self.fluids));
            self.top_up(&mut goods, &mut fluids);
            (self.goods, self.fluids) = (goods, fluids);
            self.hall.run(1_000);
        }
    }

    /// 照手算的数备好料，之后 [`Works::run`] 时送进去。
    pub fn feed(&mut self) {
        (self.goods, self.fluids) = (self.case.goods.to_vec(), self.case.fluids.to_vec());
    }

    /// 除了 `without` 别的料都管够，跑够一轮生产的时间。
    pub fn starve(&mut self, without: &str) -> HallView {
        let plenty = |list: &[(&'static str, u32)]| -> Vec<_> {
            let much = |&(key, _): &(&'static str, u32)| match key == without {
                true => (key, 0),
                false => (key, 1_000_000),
            };
            list.iter().map(much).collect()
        };
        (self.goods, self.fluids) = (plenty(self.case.goods), plenty(self.case.fluids));
        self.run(self.case.ms);
        self.view()
    }

    /// 出口里一共有什么。
    pub fn shipped(&self) -> Shipped {
        let mut all = Shipped::new();
        for &at in &self.outs {
            let read = |m: &Machine| m.output.items();
            for (id, n) in self.hall.state.industry.read_machine(at, read).unwrap() {
                *all.entry((false, id)).or_default() += n;
            }
        }
        for &at in &self.drains {
            let read = |m: &Machine| m.tanks_out[0].read().unwrap().contents();
            if let Some((id, ml)) = self.hall.state.industry.read_machine(at, read).unwrap() {
                *all.entry((true, id)).or_default() += ml;
            }
        }
        all
    }

    /// 出口里的成品件数。
    pub fn made(&self) -> u32 {
        let key = (false, self.hall.item(self.case.made.0));
        self.shipped().get(&key).copied().unwrap_or(0)
    }

    /// 敲掉出料口上方两格的外墙，返回敲掉的是什么，好补回去。
    pub fn knock(&mut self) -> (BlockPos, BlockId) {
        let at = self.outs[0].offset([0, 2, 0]);
        let old = self.hall.world.block(at).unwrap();
        self.hall.world.set_block(at, AIR);
        (at, old)
    }

    /// 存盘，从盘上另开一份接着跑。
    pub fn reload(&mut self) {
        static TURN: AtomicU32 = AtomicU32::new(0);
        let turn = TURN.fetch_add(1, Ordering::Relaxed);
        let name = format!("mw-plant-accept-{}-{turn}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let mut store = DirStore::create(&dir, &self.hall.reg, Default::default()).unwrap();
        self.hall.flush();
        assert!(self.hall.state.save_domains(&mut store).is_empty());
        let mut back = Hall::open(Some(&mut store));
        back.state.align(self.hall.now, &mut store).unwrap();
        back.now = self.hall.now;
        // 和进游戏一样，区块一块块装进来。
        back.world = World::new();
        for (pos, chunk) in self.hall.world.shared_chunks() {
            back.world.insert_chunk(pos, (*chunk).clone());
        }
        back.flush();
        self.hall = back;
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
