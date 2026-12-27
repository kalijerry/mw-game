//! 各连通块的残量、用电和充电互不影响。停电原因却看全网最后一个还没用完的供给，
//! 所以沿用局部结果时也要按本次申请的全局顺序，重放用尽的端口和局部失败。

use super::{priority, run, Supply};
use crate::route::Routes;
use crate::supplies::Supplies;
use crate::{AllocInput, Allocation, Grid, LoadReq, Power, TermStatus, Wait};

const SKIP: usize = usize::MAX;

/// 只随布线重建。记录的是固定名次，临时断供的端口不进活动表，也不改变别人的名次。
pub(crate) struct Partition {
    order: Vec<Supply>,
    routes: Routes<'static>,
    history: History,
}

#[derive(Default)]
pub(super) struct History {
    index: Vec<usize>,
    parts: Vec<Part>,
}

#[derive(Default)]
struct Part {
    // 只保存全网申请表中的下标，不再复制一份申请。
    loads: Vec<usize>,
    dirty: bool,
    cursor: usize,
    events: Vec<Event>,
}

#[derive(Clone, Copy)]
pub(super) enum Event {
    Spent(usize),
    Granted,
    Denied(Option<(usize, Wait)>),
}

impl Partition {
    pub(crate) fn new(grid: &Grid) -> Self {
        let (spec, topo) = (grid.spec(), grid.topology());
        let routes = Routes::owned(spec, topo);
        let mut history = History::default();
        history.index.resize(spec.nodes, SKIP);
        // 只为实际有线路的连通块分配记录。孤立节点不需要找路。
        for link in &spec.links {
            if topo.link_usable(link) {
                let index = &mut history.index[routes.root(link.a)];
                if *index == SKIP {
                    *index = history.parts.len();
                    history.parts.push(Part::default());
                }
            }
        }
        // 同一台储能的各口共用功率限额，连通块之间也可能相互影响。
        // 涉及的块仍一起实时求解，其余块照常沿用。
        for store in &spec.stores {
            if let Some(primary) = store.shared {
                for node in [store.port.node, spec.stores[primary].port.node] {
                    if let Some(index) = history.index.get_mut(routes.root(node)) {
                        *index = SKIP;
                    }
                }
            }
        }
        Self {
            order: priority(spec, |&s| match s {
                Supply::Source(i) => topo.source_status[i] == TermStatus::Ok,
                Supply::Store(i) => topo.store_status[i] == TermStatus::Ok,
            }),
            routes,
            history,
        }
    }

    pub(crate) fn allocate(
        &mut self,
        input: &AllocInput,
        previous_loads: &[LoadReq],
        before: &[(Power, Power)],
        now: &[(Power, Power)],
        previous: &Allocation,
    ) -> Allocation {
        let spec = input.spec;
        let routes = &mut self.routes;
        routes.reset();
        let history = &mut self.history;
        for part in &mut history.parts {
            part.dirty = before.is_empty();
            part.cursor = 0;
        }
        let nodes = spec
            .sources
            .iter()
            .map(|s| s.port.node)
            .chain(spec.stores.iter().map(|s| s.port.node));
        for (node, (old, new)) in nodes.zip(before.iter().zip(now)) {
            if old != new {
                if let Some(part) = history.part(routes.root(node)) {
                    part.dirty = true;
                }
            }
        }
        // 跨厂申请可以任意穿插，编号只用来回填结果。块内先后、端口和需求必须完全一致。
        for (index, &load) in input.loads.iter().enumerate() {
            if let Some(part) = history.part(routes.root(load.port.node)) {
                part.observe(previous_loads, index, load);
            }
        }
        for part in &mut history.parts {
            if part.cursor != part.loads.len() {
                part.dirty = true;
                part.loads.truncate(part.cursor);
            }
            if part.dirty {
                part.events.clear();
            }
            part.cursor = 0;
        }

        let mut answer = run(input, routes, u64::MAX, Some(&self.order), history)
            .expect("an unlimited search finishes");
        let reused = |node| history.reused(routes.root(node));
        for (i, source) in spec.sources.iter().enumerate() {
            if reused(source.port.node) {
                answer.source_out[i] = previous.source_out[i];
            }
        }
        for (i, store) in spec.stores.iter().enumerate() {
            if reused(store.port.node) {
                answer.store_in[i] = previous.store_in[i];
                answer.store_out[i] = previous.store_out[i];
            }
        }
        for (i, link) in spec.links.iter().enumerate() {
            if reused(link.a) {
                answer.link_used[i] = previous.link_used[i];
            }
        }
        answer
    }
}

impl Part {
    fn observe(&mut self, previous: &[LoadReq], index: usize, load: LoadReq) {
        if let Some(old) = self.loads.get_mut(self.cursor) {
            let last = previous[*old];
            self.dirty |= last
                != LoadReq {
                    id: last.id,
                    ..load
                };
            *old = index;
        } else {
            self.dirty = true;
            self.loads.push(index);
        }
        self.cursor += 1;
    }
}

impl History {
    fn part(&mut self, root: usize) -> Option<&mut Part> {
        self.parts.get_mut(*self.index.get(root)?)
    }

    pub(super) fn reused(&self, root: usize) -> bool {
        self.index
            .get(root)
            .and_then(|&i| self.parts.get(i))
            .is_some_and(|p| !p.dirty)
    }

    pub(super) fn record(&mut self, root: usize, event: Event) {
        if let Some(part) = self.part(root) {
            debug_assert!(part.dirty);
            part.events.push(event);
        }
    }

    pub(super) fn replay(&mut self, root: usize, active: &mut Supplies) -> Option<Wait> {
        let part = self.part(root).filter(|p| !p.dirty)?;
        loop {
            let event = part.events[part.cursor];
            part.cursor += 1;
            match event {
                Event::Spent(rank) => active.exhaust(root, rank),
                Event::Granted => return Some(Wait::None),
                Event::Denied(failure) => return Some(active.wait(root, failure)),
            }
        }
    }
}

/// 搜索步数独立于机器快慢。每个厂区有一条电缆，送电和充电各走一次。
#[test]
fn search_work_follows_changed_components() {
    use crate::{ChargeMode, GridSpec, Link, LinkKind, Port, Source, SourceKind, Store};

    let port = |node| Port {
        node,
        tier: 0,
        width: 1,
        seq: 0,
    };
    let mut spec = GridSpec {
        nodes: 100,
        ..GridSpec::default()
    };
    let mut loads = Vec::new();
    for id in 0..50 {
        let a = id * 2;
        let b = a + 1;
        spec.links.push(Link {
            a,
            b,
            kind: LinkKind::Diode,
            capacity: 10,
        });
        spec.sources.push(Source {
            port: port(a),
            kind: SourceKind::Free,
            priority: 0,
            max_output: 10,
        });
        spec.stores.push(Store {
            port: port(b),
            capacity: 1000,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 1,
            shared: None,
        });
        loads.push(LoadReq {
            id,
            port: port(b),
            min_tier: 0,
            demand: 1,
        });
    }
    let mut grid = Grid::new(spec);
    for id in 0..50 {
        grid.set_free_output(id, 10);
    }
    let mut plan = Partition::new(&grid);
    let mut before = Vec::new();
    let mut previous_loads = Vec::new();
    let mut previous = Allocation::default();
    let mut supply = vec![(10, 0); 50];
    supply.extend([(0, 10); 50]);
    let mut check = |grid: &Grid, loads: &[LoadReq], supply: &[(Power, Power)]| {
        previous = plan.allocate(
            &grid.allocation_input(loads),
            &previous_loads,
            &before,
            supply,
            &previous,
        );
        previous_loads = loads.to_vec();
        assert_eq!(previous, grid.dispatch(loads));
        before = supply.to_vec();
        plan.routes.spent
    };
    let cold = check(&grid, &loads, &supply);
    assert!(cold > 0);
    loads[0].demand = 3;
    assert_eq!(check(&grid, &loads, &supply) * 50, cold);
    loads.reverse();
    assert_eq!(check(&grid, &loads, &supply), 0);
    grid.set_free_output(25, 8);
    supply[25] = (8, 0);
    assert_eq!(check(&grid, &loads, &supply) * 50, cold);
}
