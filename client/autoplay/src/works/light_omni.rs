//! 轻量版收尾实跑：从“第一次自动下单”往后，走完七件核心和万象仪的任务链。
//!
//! 作弊的部分：任务要“持有”的东西和核心的直接用料用 `/give` 发，去外域用 `/dim`。
//! 实做的部分：摆库网下第一张单、组装机合七件核心、工作台合万象仪。
//! 时间锁在正午，省得夜里的怪打断。做没做成只看任务书记下没有。

use crate::bot::{Bot, Stuck};
use crate::know::How;
use mw_packs::quests::{Book, Layer, Task};
use mw_packs::Edition;

/// 七件终极核心；物品键是 `omni_core_` 加上这个名字，任务是 `light:core_` 加上它。
const CORES: [&str; 7] = [
    "factory",
    "magic",
    "kitchen",
    "apiary",
    "expedition",
    "voyage",
    "village",
];
/// 超平坦世界的地面上一层。
const GROUND: mw_world::Coord = 65;
/// 终局任务。
const GOAL: &str = "light:omni";
/// 下单前要先备好的东西。
const ORDER_KIT: [(&str, u32); 8] = [
    ("vault_rack", 1),
    ("vault_line_light", 4), // 下单那步摆两段、按段各留两件
    ("vault_term_craft", 1),
    ("vault_term_card", 1),
    ("vault_assembler", 1),
    ("vault_disk_1", 1),
    ("plank", 2),
    ("vault_rcard_blank", 1),
];
/// 组装机和它的供电（超平坦世界里默认走风机）。
const POWER_KIT: [(&str, u32); 5] = [
    ("assembler", 1),
    ("wind_hub", 1),
    ("generator", 1),
    ("cable", 8),
    ("coal", 64),
];

fn light_book() -> Result<Book, Stuck> {
    let mut layers = Vec::new();
    for text in Edition::Light.quest_layers() {
        layers.push(Layer::from_json(text).map_err(|e| e.to_string())?);
    }
    Ok(Book::build(&layers).0)
}

/// `id` 和它的全部前置，前置排在前面。
fn chain(book: &Book, id: &str, out: &mut Vec<String>) {
    if out.iter().any(|have| have == id) {
        return;
    }
    for before in book.quest(id).into_iter().flat_map(|q| &q.requires) {
        chain(book, before, out);
    }
    out.push(id.to_owned());
}

impl Bot {
    /// 走完终局任务链，返回拿到的万象仪件数。
    pub fn run_light_omni(&mut self) -> Result<u32, Stuck> {
        let book = light_book()?;
        let mut order = Vec::new();
        chain(&book, GOAL, &mut order);
        self.cheat("/time set noon".into())?;
        self.cheat("/time freeze on".into())?;
        for id in &order {
            let quest = book.quest(id).ok_or_else(|| format!("没有任务 {id}"))?;
            let core = CORES.iter().find(|c| *id == format!("light:core_{c}"));
            if let Some(core) = core {
                self.make_core(core)?;
            } else if id == GOAL {
                self.craft_omni()?;
            } else {
                for task in &quest.tasks {
                    self.grant(task)?;
                }
            }
            self.expect_recorded(id)?;
            eprintln!("  任务书记下 {id}");
            // 存东西用的箱子备着，免得半路去砍树做。
            if self.have("chest") < 2 {
                self.give("chest", 2)?;
            }
        }
        Ok(self.have("omni_instrument"))
    }

    /// 前置任务的条件：能实做的实做，其余发下来。
    fn grant(&mut self, task: &Task) -> Result<(), Stuck> {
        match task {
            Task::Have { item, count } => {
                let key = item.all().first().cloned().unwrap_or_default();
                let key = key.rsplit(':').next().unwrap_or_default().to_owned();
                self.tidy()?;
                self.give(&key, *count)
            }
            Task::Visit { dimension, .. } => {
                self.cheat(format!("/dim {dimension}"))?;
                self.wait(5.0);
                self.cheat("/dim base:overworld".into())?;
                self.wait(5.0);
                Ok(())
            }
            Task::Signal { key, .. } if key == "vault:order_done" => {
                // 下单那一步自己会把这些记作留用，这里再留一次它就要去另做一份。
                self.tidy()?;
                for (item, n) in ORDER_KIT {
                    self.give(item, n)?;
                }
                self.clear_ground()?;
                self.run_first_order()
            }
            other => Err(format!("不会做这种条件：{}", other.key())),
        }
    }

    /// 超平坦地面上脚踩的那一层。超平坦世界里箱子和工作台摆在脚边，人常站到它们顶上，
    /// 摆整排东西前先走到一块空地上。
    fn clear_ground(&mut self) -> Result<(), Stuck> {
        let goal = self.feet() + glam::Vec3::new(14.0, 0.0, 14.0);
        self.go(goal, &|_, c| c.y == GROUND && c.x > 8 && c.z > 8)?;
        eprintln!("  走到空地 {:?}", self.cell());
        Ok(())
    }

    /// 在通电的组装机上合一件核心，用料直接发。
    fn make_core(&mut self, core: &str) -> Result<(), Stuck> {
        let product = format!("omni_core_{core}");
        let ways = self.book.ways(&product).to_vec();
        let way = ways.iter().find(|w| w.station() == Some("assembler"));
        let way = way
            .ok_or_else(|| format!("{product} 没有组装机做法"))?
            .clone();
        for (item, n) in POWER_KIT {
            if self.placed("assembler").is_none() {
                self.tidy()?;
                // 不记留用：接电时自己会去拿，留用了它就要另做一份。
                self.give(item, n)?;
            }
        }
        for (item, n) in &way.inputs {
            self.tidy()?;
            self.give(item, *n)?;
            self.keep(item, *n);
        }
        self.process("assembler", &way, 1, 0)?;
        for (item, n) in &way.inputs {
            self.release(item, *n);
        }
        match self.have(&product) {
            0 => Err(format!("组装机没出 {product}")),
            _ => {
                self.keep(&product, 1);
                eprintln!("  组装机合出 {product}");
                Ok(())
            }
        }
    }

    /// 在工作台上拿手里的核心合万象仪。代玩的估价算不出核心的完整做法，所以直接挑用料
    /// 手里都有的那条配方来合。
    fn craft_omni(&mut self) -> Result<(), Stuck> {
        let way = self
            .book
            .ways("omni_instrument")
            .iter()
            .find_map(|w| match &w.how {
                How::Grid(id) if w.inputs.iter().all(|(k, n)| self.have(k) >= *n) => {
                    Some(id.clone())
                }
                _ => None,
            });
        let id = way.ok_or("手里的核心凑不出万象仪的任何一条配方")?;
        self.tidy()?;
        self.give("workbench", 1)?;
        self.craft(&id, 1, 0)?;
        eprintln!("  工作台合出万象仪（{id}）");
        Ok(())
    }

    /// 持有条件是服务端按拍子记的，等一会儿再下结论。
    fn expect_recorded(&mut self, id: &str) -> Result<(), Stuck> {
        for _ in 0..30 {
            if self.quest_rounds(&[id])?[0] > 0 {
                return Ok(());
            }
            self.wait(1.0);
        }
        Err(format!("任务书没记下 {id}"))
    }
}
