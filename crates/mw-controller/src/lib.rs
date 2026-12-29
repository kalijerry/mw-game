//! 工厂控制器的运行部分：按游戏时间执行 [`mw_program::Program`]，在起了名字的方块间搬运。
//!
//! 本包不认识方块和物品表：宿主按坐标给出容器的 [`ItemStore`]，按规则给出物品集合。
//! 一件物品任何时刻只在一处：来源、目标，或控制器的暂存（目标和来源都收不下时）。
//! 执行只取决于推进的游戏毫秒数，分几步推进结果相同。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod exec;
pub mod orchestrator;
mod save;
mod site;

pub use site::{Site, Status};

use mw_filter::Rule;
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_program::{Check, Error, Program, Stmt};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 一个容器的共享句柄。
pub type Store = Shared<dyn ItemStore>;

pub use mw_program::MAX_LABELLED;

/// 一条搬运语句一次最多处理的物品种数。
pub const MOVE_KINDS: usize = 32;

/// 一台控制器。
pub struct Controller {
    program: Program,
    /// 规则文本到放行集合，装程序时由宿主算好。
    sets: BTreeMap<String, BTreeSet<u32>>,
    labels: BTreeMap<BlockPos, String>,
    /// 累计游戏毫秒。
    clock: u64,
    /// 各触发器下次执行的时刻。
    due: Vec<u64>,
    held: Vec<Stack>,
    /// 调度控制器：能看机器状态、下单、读写信号、开停机。
    dispatch: bool,
    /// 程序停掉的机器。
    stopped: BTreeSet<BlockPos>,
    /// 程序输出的信号强度。
    output: u8,
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            program: Program {
                triggers: Vec::new(),
            },
            sets: BTreeMap::new(),
            labels: BTreeMap::new(),
            clock: 0,
            due: Vec::new(),
            held: Vec::new(),
            dispatch: false,
            stopped: BTreeSet::new(),
            output: 0,
        }
    }
}

fn rules<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a Rule>) {
    for stmt in stmts {
        match stmt {
            Stmt::Move(m) => out.extend(m.filter.as_ref()),
            Stmt::Restock { item, .. } => out.push(item),
            Stmt::Switch { .. } | Stmt::Feed(_) | Stmt::Emit(_) => {}
            Stmt::If(i) => {
                if let Check::Stock { filter, .. } = &i.check {
                    out.push(filter);
                }
                rules(&i.then, out);
                rules(&i.other, out);
            }
        }
    }
}

impl Controller {
    /// 一台空的调度控制器。
    pub fn dispatcher() -> Self {
        Self {
            dispatch: true,
            ..Self::default()
        }
    }

    /// 是不是调度控制器。
    pub fn is_dispatcher(&self) -> bool {
        self.dispatch
    }

    /// 程序停掉的机器，宿主照此停机。换程序或去掉名字后放开。
    pub fn stopped(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.stopped.iter().copied()
    }

    /// 控制器输出的信号强度，0 到 15。
    pub fn output(&self) -> u8 {
        self.output
    }

    /// 当前程序。
    pub fn program(&self) -> &Program {
        &self.program
    }

    /// 装上一份程序；`select` 把每条规则判定成物品编号。超限时保留原程序。
    pub fn set_program(
        &mut self,
        program: Program,
        select: impl FnMut(&Rule) -> Vec<u32>,
    ) -> Result<(), Error> {
        mw_program::validate_for_save(&program)?;
        if program.needs_dispatch() && !self.dispatch {
            let message = "这台控制器只会搬运和数库存，要用调度控制器";
            return Err(Error {
                line: 0,
                message: message.into(),
            });
        }
        self.stopped.clear();
        self.output = 0;
        self.install(program, select);
        Ok(())
    }

    // 仅接收已验证可回存的程序。读档已完成解析，不再重复分词。
    fn install(&mut self, program: Program, mut select: impl FnMut(&Rule) -> Vec<u32>) {
        let mut all = Vec::new();
        for t in &program.triggers {
            rules(&t.body, &mut all);
        }
        self.sets = all
            .into_iter()
            .map(|r| (r.encode(), select(r).into_iter().collect()))
            .collect();
        self.due = program
            .triggers
            .iter()
            .map(|t| self.clock + u64::from(t.every) * 1000)
            .collect();
        self.program = program;
    }

    /// 给一个方块起名或改名；`None` 去掉。超过 [`MAX_LABELLED`] 时返回 `false`。
    pub fn set_label(&mut self, pos: BlockPos, label: Option<String>) -> bool {
        match label {
            Some(label) => {
                if self.labels.len() >= MAX_LABELLED && !self.labels.contains_key(&pos) {
                    return false;
                }
                self.labels.insert(pos, label);
            }
            None => {
                self.stopped.remove(&pos);
                self.labels.remove(&pos);
            }
        }
        true
    }

    /// 起了名字的方块，按坐标排序。
    pub fn labels(&self) -> impl Iterator<Item = (BlockPos, &str)> {
        self.labels.iter().map(|(&p, l)| (p, l.as_str()))
    }

    /// 暂存的物品。控制器被拆时宿主要把它们掉出来。
    pub fn held(&self) -> &[Stack] {
        &self.held
    }

    /// 推进 `ms` 游戏毫秒，执行到点的触发器，按时刻先后、同刻按书写顺序。
    ///
    /// `budget` 是本刻可用的容器操作数，多台控制器共用；用完后到点的触发器顺延。
    /// 只给得出容器的宿主用它；调度控制器用 [`Self::advance_on`]。
    pub fn advance(
        &mut self,
        ms: u32,
        resolve: &mut dyn FnMut(BlockPos) -> Option<Store>,
        budget: &mut u32,
    ) {
        self.advance_on(ms, &mut site::Stores(resolve), budget);
    }

    /// 同 [`Self::advance`]，但宿主还能答机器状态、信号并接补单。
    pub fn advance_on(&mut self, ms: u32, site: &mut dyn Site, budget: &mut u32) {
        self.clock += u64::from(ms);
        while *budget > 0 {
            let next = self.due.iter().enumerate().min_by_key(|(i, &at)| (at, *i));
            let Some((index, &at)) = next else { return };
            if at > self.clock {
                return;
            }
            self.due[index] = at + u64::from(self.program.triggers[index].every) * 1000;
            exec::run(self, index, site, budget);
        }
    }
}
