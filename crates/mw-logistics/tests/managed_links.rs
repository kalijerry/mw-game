//! 托管线集在跨频率推进、串联级联唤醒与反向交付下的等价性回归测试。

use mw_logistics::belt::{Line, LineState, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::LinkSet;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::supply::{Stock, SupplyWatch};
use mw_logistics::{ItemId, Stack};
use mw_power::PowerClient;
use std::sync::{Arc, RwLock};

struct Source {
    chest: Chest,
    supply: Stock,
    asked: u64,
}

impl ItemStore for Source {
    fn give(&mut self, stack: Stack) -> u32 {
        let taken = self.chest.give(stack);
        self.supply.note();
        taken
    }
    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        self.asked += 1;
        self.chest.take(max, filter)
    }
    fn supply_watch(&self) -> Option<SupplyWatch> {
        Some(self.supply.watch())
    }
}

struct Side {
    set: LinkSet,
    sources: Vec<Shared<Source>>,
    sinks: Vec<Shared<Chest>>,
}

impl Side {
    fn new(polling: bool) -> Self {
        let sources: Vec<_> = (0..4)
            .map(|_| {
                Arc::new(RwLock::new(Source {
                    chest: Chest::new(2, 16),
                    supply: Stock::default(),
                    asked: 0,
                }))
            })
            .collect();
        let sinks: Vec<_> = (0..3)
            .map(|_| Arc::new(RwLock::new(Chest::new(2, 16))))
            .collect();
        let narrow = Segment {
            service_ms: 137,
            packet: 3,
        };
        let lines = (0..9)
            .map(|i| ItemLink {
                line: Line::new([vec![Segment::FAST; i % 3], vec![narrow]].concat()),
                pump: None,
                motor: None,
                src: sources[i % 4].clone(),
                dst: sinks[i % 3].clone(),
            })
            .collect();
        let set = if polling {
            LinkSet::polling(lines, vec![])
        } else {
            LinkSet::new(lines, vec![])
        };
        Self {
            set,
            sources,
            sinks,
        }
    }

    fn states(&mut self) -> Vec<LineState> {
        self.set.materialize();
        self.set.items.iter().map(|l| l.line.capture()).collect()
    }

    fn asked(&self) -> u64 {
        self.sources.iter().map(|s| s.read().unwrap().asked).sum()
    }
}

/// 托管模式在 20/60/120 Hz 推进与显式标记修改后，状态与逐线轮询一致且显著减少空问。
#[test]
fn managed_link_set_matches_polling_across_rates() {
    let rates: [&[u64]; 3] = [&[50], &[16, 17, 17], &[8, 8, 9, 8, 8, 9]];
    let mut reference = None;
    for (ri, pattern) in rates.iter().enumerate() {
        let mut sides = [Side::new(false), Side::new(true)];
        sides[0].set.set_managed(true);
        let (mut now, mut k) = (0u64, 0usize);
        while now < 4_000 {
            let dt = pattern[k % pattern.len()];
            k += 1;
            now += dt;
            for s in &mut sides {
                if now == 500 || now == 1_500 || now == 2_500 {
                    let item = (now / 500 % 3) as u32;
                    s.sources[(now / 500) as usize % 4]
                        .write()
                        .unwrap()
                        .give(Stack { item, count: 6 });
                }
                if now == 1_000 {
                    s.set.items[2].line.whitelist = vec![1];
                    s.set.mark_edited();
                } else if now == 2_000 {
                    s.set.items[3].line.limit = Some(4);
                    s.set.mark_edited();
                }
                s.set.deliver(now);
                s.set.step(now, &[]);
                assert_eq!(s.set.requests(now), vec![]);
            }
            assert_eq!(
                sides[0].set.next_event_ms(now),
                sides[1].set.next_event_ms(now),
                "rate {ri} at {now}"
            );
        }
        let [a, b] = &mut sides;
        assert_eq!(a.states(), b.states(), "rate {ri}");
        let sinks_a: Vec<_> = a.sinks.iter().map(|c| c.read().unwrap().clone()).collect();
        let sinks_b: Vec<_> = b.sinks.iter().map(|c| c.read().unwrap().clone()).collect();
        assert_eq!(sinks_a, sinks_b, "rate {ri}");
        assert!(
            a.asked() * 2 < b.asked(),
            "rate {ri}: {} {}",
            a.asked(),
            b.asked()
        );
        if let Some((ref prev_states, ref prev_sinks)) = reference {
            assert_eq!(&a.states(), prev_states, "rate {ri} vs 20Hz states");
            assert_eq!(&sinks_a, prev_sinks, "rate {ri} vs 20Hz sinks");
        } else {
            reference = Some((a.states(), sinks_a));
        }
    }
}

/// 串联线 `0 -> mid -> 1 -> mid2 -> 2` 与反向线 `1 -> mid -> 0` 在单次 `deliver(now)` 后
/// 的 `next_event_ms(now)`、线状态和 `20/60/120 Hz` 推进必须与逐线轮询完全一致。
#[test]
fn managed_cascade_matches_polling_across_rates() {
    let make = || Arc::new(RwLock::new(Chest::new(2, 64)));
    let seg = || {
        vec![Segment {
            service_ms: 100,
            packet: 4,
        }]
    };
    let build = |mode: u8, reverse: bool| {
        let (src, mid, mid2, dst) = (make(), make(), make(), make());
        src.write().unwrap().give(Stack { item: 1, count: 4 });
        let lines = if reverse {
            vec![
                ItemLink {
                    line: Line::new(seg()),
                    pump: None,
                    motor: None,
                    src: mid.clone(),
                    dst: dst.clone(),
                },
                ItemLink {
                    line: Line::new(seg()),
                    pump: None,
                    motor: None,
                    src: src.clone(),
                    dst: mid.clone(),
                },
            ]
        } else {
            vec![
                ItemLink {
                    line: Line::new(seg()),
                    pump: None,
                    motor: None,
                    src: src.clone(),
                    dst: mid.clone(),
                },
                ItemLink {
                    line: Line::new(seg()),
                    pump: None,
                    motor: None,
                    src: mid.clone(),
                    dst: mid2.clone(),
                },
                ItemLink {
                    line: Line::new(seg()),
                    pump: None,
                    motor: None,
                    src: mid2.clone(),
                    dst: dst.clone(),
                },
            ]
        };
        let mut set = match mode {
            0 => {
                let mut s = LinkSet::new(lines, vec![]);
                s.set_managed(true);
                s
            }
            1 => LinkSet::new(lines, vec![]),
            _ => LinkSet::polling(lines, vec![]),
        };
        set.deliver(0);
        set.deliver(50);
        (set, dst)
    };
    for reverse in [false, true] {
        let mut managed = build(0, reverse);
        let mut plain = build(1, reverse);
        let mut polled = build(2, reverse);
        managed.0.deliver(100);
        plain.0.deliver(100);
        polled.0.deliver(100);
        let want_next = polled.0.next_event_ms(100);
        assert_eq!(
            managed.0.next_event_ms(100),
            want_next,
            "reverse={reverse} next@100"
        );
        assert_eq!(
            plain.0.next_event_ms(100),
            want_next,
            "reverse={reverse} plain@100"
        );
        managed.0.materialize();
        plain.0.materialize();
        polled.0.materialize();
        let states = |s: &LinkSet| s.items.iter().map(|l| l.line.capture()).collect::<Vec<_>>();
        assert_eq!(
            states(&managed.0),
            states(&polled.0),
            "reverse={reverse} states@100"
        );
        assert_eq!(
            states(&plain.0),
            states(&polled.0),
            "reverse={reverse} plain states@100"
        );
    }
    let rates: [&[u64]; 3] = [&[50], &[16, 17, 17], &[8, 8, 9, 8, 8, 9]];
    let mut ref_end = None;
    for (ri, pat) in rates.iter().enumerate() {
        let mut a = build(0, false);
        let mut b = build(2, false);
        let (mut now, mut k) = (50u64, 0usize);
        while now < 600 {
            now += pat[k % pat.len()];
            k += 1;
            a.0.step(now, &[]);
            b.0.step(now, &[]);
            assert_eq!(
                a.0.next_event_ms(now),
                b.0.next_event_ms(now),
                "rate {ri} t={now}"
            );
        }
        a.0.materialize();
        b.0.materialize();
        let snap = |p: &(LinkSet, Shared<Chest>)| {
            (
                p.0.items
                    .iter()
                    .map(|l| l.line.capture())
                    .collect::<Vec<_>>(),
                p.1.read().unwrap().total(),
            )
        };
        assert_eq!(snap(&a), snap(&b), "rate {ri}");
        if let Some(ref prev) = ref_end {
            assert_eq!(&snap(&a), prev, "rate {ri} vs 20Hz");
        } else {
            ref_end = Some(snap(&a));
        }
    }
}
