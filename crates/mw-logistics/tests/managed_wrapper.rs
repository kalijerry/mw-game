//! 托管线集在串联级联唤醒与包装/转发式端点下的单调用语义回归测试。

use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::LinkSet;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{ItemId, Stack};
use mw_power::PowerClient;
use std::sync::{Arc, RwLock};

fn seg() -> Vec<Segment> {
    vec![Segment {
        service_ms: 100,
        packet: 4,
    }]
}

fn chest() -> Shared<Chest> {
    Arc::new(RwLock::new(Chest::new(2, 64)))
}

fn link(src: Shared<dyn ItemStore>, dst: Shared<dyn ItemStore>) -> ItemLink {
    ItemLink {
        line: Line::new(seg()),
        pump: None,
        motor: None,
        src,
        dst,
    }
}

fn caps(s: &mut LinkSet) -> Vec<mw_logistics::belt::LineState> {
    s.materialize();
    s.items.iter().map(|l| l.line.capture()).collect()
}

/// 包装/转发式端点（外层 `Arc` 与下游观察的内层 `Arc` 不同）在单次 `deliver(100)`
/// 后也必须同调用唤醒下游休眠线并保住反向不重跑语义。
#[test]
fn managed_wrapper_cascade_matches_polling() {
    struct Forward(Shared<Chest>);
    impl ItemStore for Forward {
        fn give(&mut self, stack: Stack) -> u32 {
            self.0.write().unwrap().give(stack)
        }
        fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
            self.0.write().unwrap().take(max, filter)
        }
    }
    let build = |managed: bool, polling: bool, reverse: bool| {
        let (src, inner, dst) = (chest(), chest(), chest());
        let wrapped: Shared<dyn ItemStore> = Arc::new(RwLock::new(Forward(inner.clone())));
        src.write().unwrap().give(Stack { item: 1, count: 4 });
        let first = link(src, wrapped);
        let second = link(inner, dst);
        let lines = if reverse {
            vec![second, first]
        } else {
            vec![first, second]
        };
        let mut set = if polling {
            LinkSet::polling(lines, vec![])
        } else {
            let mut s = LinkSet::new(lines, vec![]);
            s.set_managed(managed);
            s
        };
        set.deliver(0);
        set.deliver(50);
        set
    };
    for reverse in [false, true] {
        let mut m = build(true, false, reverse);
        let mut p = build(false, true, reverse);
        m.deliver(100);
        p.deliver(100);
        assert_eq!(m.next_event_ms(100), p.next_event_ms(100), "rev={reverse}");
        assert_eq!(caps(&mut m), caps(&mut p), "rev={reverse}");
    }
}
