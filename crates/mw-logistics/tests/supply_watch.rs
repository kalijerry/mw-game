//! 来源会报告补货时，空线不再反复去取：结果必须与逐线轮询一致，且确实少问了。

mod kit;
use mw_logistics::belt::{Line, LineState, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::LinkSet;
use mw_logistics::pump::{Drive, Pump};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::supply::{Stock, SupplyWatch};
use mw_logistics::{ItemId, Stack};
use mw_power::PowerClient;
use std::sync::{Arc, RwLock};

/// 只在有货放进来时报告补货的来源，并数它被取过几次。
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
        // 前几条线两两共用来源，也共用去处。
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

#[test]
fn resting_on_an_empty_source_matches_polling() {
    let mut rng = 1u64;
    let mut roll = |n: u64| {
        rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (rng >> 33) % n
    };
    let (mut rested, mut polled) = (0, 0);
    for seed in 0..40 {
        let mut sides = [Side::new(false), Side::new(true)];
        let mut now = 0;
        for step in 0..400 {
            let (op, at, n) = (roll(24), roll(36) as usize, 1 + roll(9) as u32);
            now += [0, 0, 7, 50, 50, 50, 700][roll(7) as usize];
            for s in &mut sides {
                let item = n % 3;
                match op {
                    0 | 1 => {
                        let stack = Stack { item, count: n };
                        s.sources[at % 4].write().unwrap().give(stack);
                    }
                    2 | 3 => drop(s.sinks[at % 3].write().unwrap().take_any(n * 2)),
                    // 设置可以在线闲着的时候改。
                    4 => s.set.items[at % 9].line.whitelist = vec![item; at / 9 % 2],
                    5 => s.set.items[at % 9].line.limit = (at / 9 == 0).then_some(n),
                    6 if step > 200 => {
                        let turns = n;
                        let pump = Pump::started(Drive::Clockwork { turns }, now);
                        s.set.items[at % 9].pump = (at / 9 == 0).then_some(pump);
                    }
                    7 => {
                        let (old, _) = s.set.replace(vec![], vec![]);
                        s.set.replace(old, vec![]);
                    }
                    _ => {}
                }
                s.set.deliver(now);
                s.set.step(now, &[]);
            }
            let [a, b] = &mut sides;
            let what = format!("seed {seed}, step {step}, op {op}");
            assert_eq!(a.set.next_event_ms(now), b.set.next_event_ms(now), "{what}");
            for (a, b) in a.sinks.iter().zip(&b.sinks) {
                assert_eq!(*a.read().unwrap(), *b.read().unwrap(), "{what}");
            }
            if step % 5 == 0 {
                assert_eq!(a.states(), b.states(), "{what}");
            }
        }
        rested += sides[0].asked();
        polled += sides[1].asked();
    }
    assert!(rested * 2 < polled, "{rested} {polled}");
}

/// 线闲着的时候直接改线：塞货、装泵、换来源都立即算数。
#[test]
fn direct_edits_of_a_resting_line_count_at_once() {
    let edits: [fn(&mut ItemLink); 3] = [
        |l| {
            let cargo = Stack { item: 1, count: 3 };
            l.line.try_insert(cargo).unwrap();
        },
        |l| l.pump = Some(Pump::started(Drive::Clockwork { turns: 3 }, 30)),
        |l| {
            let mut chest = Chest::new(1, 16);
            chest.give(Stack { item: 1, count: 4 });
            l.src = Arc::new(RwLock::new(chest));
        },
    ];
    for (i, edit) in edits.into_iter().enumerate() {
        let [a, b] = [false, true].map(|polling| {
            let mut s = Side::new(polling);
            for t in [10, 20, 30] {
                s.set.deliver(t);
            }
            s.set.materialize();
            edit(&mut s.set.items[0]);
            let next = s.set.next_event_ms(30);
            for t in (30..3_000).step_by(10) {
                s.set.deliver(t);
                s.set.step(t, &[]);
            }
            let held = s.sinks[0].read().unwrap().total();
            (next, held, s.states())
        });
        assert_eq!(a, b, "edit {i}");
    }
}

/// 线上还有货时来源被整只换掉：旧计数不再动，线送空以后仍要听得到新来源补货。
#[test]
fn a_source_replaced_while_the_line_is_busy_is_still_heard() {
    let stack = Stack { item: 1, count: 4 };
    let make = || Arc::new(RwLock::new(Chest::new(2, 64)));
    let (src, dst): (Shared<Chest>, Shared<Chest>) = (make(), make());
    let line = ItemLink {
        line: Line::new(vec![Segment::NORMAL; 2]),
        pump: None,
        motor: None,
        src: src.clone(),
        dst: dst.clone(),
    };
    let mut set = LinkSet::new(vec![line], vec![]);
    set.deliver(0);
    src.write().unwrap().give(stack);
    set.deliver(50);
    *src.write().unwrap() = Chest::new(2, 64);
    (1..400).for_each(|k| set.deliver(k * 50));
    assert_eq!(dst.read().unwrap().total(), 4);
    src.write().unwrap().give(stack);
    (400..800).for_each(|k| set.deliver(k * 50));
    assert_eq!(dst.read().unwrap().total(), 8);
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
