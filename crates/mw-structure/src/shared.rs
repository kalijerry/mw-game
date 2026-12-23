//! 大蓝图和它的查找表在进程里只留一份。
//!
//! 熔星炉一张蓝图就是十万格级，进程内服务每个维度各装一份结构跟踪器，复制出来是几十兆。
//! 按方块表解析出的编号认：编号一样就是同一张图，不一样（客户端与服务端登记顺序不同）各建各的。
//! 这里只拿弱引用，用的人都丢掉以后内存照常释放。

use crate::blueprint::Blueprint;
use crate::gyro_forge_blueprint::{self as gyro, gyro_forge_blueprint};
use crate::layout::Layout;
use crate::star_forge_blueprint::{self as star, star_forge_blueprint};
use crate::tracker::Structures;
use mw_world::{BlockId, BlockRegistry};
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// 建好的蓝图和查找表，可以装进任意多个 [`Structures`]。
#[derive(Clone)]
pub struct SharedBlueprint {
    blueprint: Arc<Blueprint>,
    layout: Option<Arc<Layout>>,
}

type Built = fn(&dyn BlockRegistry) -> Option<Blueprint>;
type Named = fn() -> &'static [&'static str];
type Kept = (u8, Vec<BlockId>, Weak<Blueprint>, Option<Weak<Layout>>);

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

impl SharedBlueprint {
    /// 熔星炉和三轴天仪，按这个顺序；方块表缺哪一座用到的方块就不给哪一座。
    pub fn giants(blocks: &dyn BlockRegistry) -> Vec<Self> {
        let giants: [(Named, Built); 2] = [
            (star::block_names, star_forge_blueprint),
            (gyro::block_names, gyro_forge_blueprint),
        ];
        (0u8..)
            .zip(giants)
            .filter_map(|(which, (names, build))| Self::of(which, blocks, names(), build))
            .collect()
    }

    fn of(which: u8, blocks: &dyn BlockRegistry, names: &[&str], build: Built) -> Option<Self> {
        // 全部方块名到编号的对应就是这张图的全部输入。
        let ids: Vec<BlockId> = names
            .iter()
            .map(|name| blocks.lookup(name))
            .collect::<Option<_>>()?;
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|k| k.2.strong_count() > 0);
        for (w, known, bp, layout) in kept.iter() {
            if *w != which || *known != ids {
                continue;
            }
            let Some(blueprint) = bp.upgrade() else {
                continue;
            };
            let layout = match layout {
                Some(weak) => match weak.upgrade() {
                    Some(layout) => Some(layout),
                    None => continue,
                },
                None => None,
            };
            return Some(Self { blueprint, layout });
        }
        let blueprint = Arc::new(build(blocks)?);
        let layout = Layout::of(&blueprint, None).map(Arc::new);
        kept.push((
            which,
            ids,
            Arc::downgrade(&blueprint),
            layout.as_ref().map(Arc::downgrade),
        ));
        Some(Self { blueprint, layout })
    }
}

impl Structures {
    /// 同 [`Self::add_blueprint`]，蓝图和查找表与别的跟踪器共用。
    pub fn add_shared(&mut self, shared: SharedBlueprint) -> usize {
        self.add_parts(shared.blueprint, shared.layout)
    }

    pub(crate) fn add_parts(&mut self, bp: Arc<Blueprint>, layout: Option<Arc<Layout>>) -> usize {
        let index = self.blueprints.len();
        for &block in &bp.controllers {
            self.by_block.entry(block).or_insert(index);
        }
        self.index.add_shape(&bp);
        self.layouts.push(layout);
        self.blueprints.push(bp);
        index
    }
}
