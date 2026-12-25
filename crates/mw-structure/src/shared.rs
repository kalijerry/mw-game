//! 大蓝图和它的查找表在进程里只留一份，且首次真正遇到对应控制器时才展开构建。
//!
//! 熔星炉一张蓝图就是十万格级，进程内服务每个维度各装一份结构跟踪器，复制出来是几十兆；
//! 空世界或未造巨构时连第一份都不展开。按方块表解析出的编号认：编号一样就是同一张图，
//! 不一样（客户端与服务端登记顺序不同）各建各的。这里只拿弱引用，用的人都丢掉以后内存照常释放。

use crate::blueprint::Blueprint;
use crate::gyro_forge_blueprint::{self as gyro, GYRO_FORGE_CONTROLLER};
use crate::layout::Layout;
use crate::star_forge_blueprint::{self as star, STAR_FORGE_CONTROLLER};
use crate::tracker::Structures;
use mw_world::{BlockId, BlockRegistry};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

pub(crate) type BuiltParts = (Arc<Blueprint>, Option<Arc<Layout>>);

/// 建好的蓝图和查找表（或按需构建的延迟句柄），可以装进任意多个 [`Structures`]。
#[derive(Clone)]
pub struct SharedBlueprint {
    controllers: Vec<BlockId>,
    loader: DeferredGiant,
}

#[derive(Clone)]
pub(crate) struct DeferredGiant {
    which: u8,
    names: &'static [&'static str],
    ids: Arc<[BlockId]>,
    build: Built,
}

impl DeferredGiant {
    fn load(&self) -> BuiltParts {
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|k| k.2.strong_count() > 0);
        for (w, known, bp, layout) in kept.iter() {
            if *w != self.which || known.as_slice() != self.ids.as_ref() {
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
            return (blueprint, layout);
        }
        let lookup = |name: &str| {
            self.names
                .iter()
                .position(|&entry| entry == name)
                .map(|i| self.ids[i])
        };
        let blueprint = Arc::new((self.build)(&lookup).expect("开服时已核对全部蓝图方块"));
        let layout = Layout::of(&blueprint, None).map(Arc::new);
        kept.push((
            self.which,
            self.ids.to_vec(),
            Arc::downgrade(&blueprint),
            layout.as_ref().map(Arc::downgrade),
        ));
        (blueprint, layout)
    }
}

/// 跟踪器里的单张蓝图槽位：普通蓝图就绪，巨构蓝图按需展开且跨维度共享。
pub(crate) enum BlueprintSlot {
    Ready(Arc<Blueprint>, Option<Arc<Layout>>),
    Deferred {
        loader: DeferredGiant,
        loaded: OnceLock<BuiltParts>,
    },
}

impl BlueprintSlot {
    pub(crate) fn get(&self) -> (&Arc<Blueprint>, &Option<Arc<Layout>>) {
        match self {
            Self::Ready(bp, layout) => (bp, layout),
            Self::Deferred { loader, loaded } => {
                let (bp, layout) = loaded.get_or_init(|| loader.load());
                (bp, layout)
            }
        }
    }
}

type Built = fn(&dyn Fn(&str) -> Option<BlockId>) -> Option<Blueprint>;
type Named = fn() -> &'static [&'static str];
type Kept = (u8, Vec<BlockId>, Weak<Blueprint>, Option<Weak<Layout>>);

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

impl SharedBlueprint {
    /// 熔星炉和三轴天仪，按这个顺序；方块表缺哪一座用到的方块就不给哪一座。
    /// 只核对方块存在并记下控制器编号，蓝图与查找表在首次遇到控制器或查询时才展开。
    pub fn giants(blocks: &dyn BlockRegistry) -> Vec<Self> {
        let giants: [(Named, &'static str, Built); 2] = [
            (star::block_names, STAR_FORGE_CONTROLLER, star::build_with),
            (gyro::block_names, GYRO_FORGE_CONTROLLER, gyro::build_with),
        ];
        (0u8..)
            .zip(giants)
            .filter_map(|(which, (names, controller, build))| {
                Self::of(which, blocks, names(), controller, build)
            })
            .collect()
    }

    fn of(
        which: u8,
        blocks: &dyn BlockRegistry,
        names: &'static [&'static str],
        controller: &str,
        build: Built,
    ) -> Option<Self> {
        // 全部方块名到编号的对应就是这张图的全部输入。
        let ids: Vec<BlockId> = names
            .iter()
            .map(|name| blocks.lookup(name))
            .collect::<Option<_>>()?;
        let ctrl = blocks.lookup(controller)?;
        Some(Self {
            controllers: vec![ctrl],
            loader: DeferredGiant {
                which,
                names,
                ids: ids.into(),
                build,
            },
        })
    }
}

impl Structures {
    /// 同 [`Self::add_blueprint`]，蓝图和查找表与别的跟踪器共用；延迟蓝图在首次用到时才展开。
    pub fn add_shared(&mut self, shared: SharedBlueprint) -> usize {
        let index = self.blueprints.len();
        for block in shared.controllers {
            self.by_block.entry(block).or_insert(index);
        }
        self.index.add_deferred();
        self.blueprints.push(BlueprintSlot::Deferred {
            loader: shared.loader,
            loaded: OnceLock::new(),
        });
        index
    }

    pub(crate) fn add_parts(&mut self, bp: Arc<Blueprint>, layout: Option<Arc<Layout>>) -> usize {
        let index = self.blueprints.len();
        for &block in &bp.controllers {
            self.by_block.entry(block).or_insert(index);
        }
        self.index.add_shape(&bp);
        self.blueprints.push(BlueprintSlot::Ready(bp, layout));
        index
    }
}
