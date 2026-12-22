//! 与逐步从头重算的朴素模型对照：随机摆拆、换设置、改信号源，两边每一步都要一致。

use mw_signal::{Activity, Cell, Change, Circuit, Dir, Op, Part};
use std::collections::{BTreeMap, BTreeSet};

const FACES: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

fn add(a: Cell, b: Cell) -> Cell {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// 朴素模型：不缓存网，每步沿线搜索。
#[derive(Default)]
struct Model {
    parts: BTreeMap<Cell, Part>,
    out: BTreeMap<Cell, u8>,
    goal: BTreeMap<Cell, u8>,
    sink: BTreeMap<Cell, u8>,
    queue: Vec<(u64, Cell, u8)>,
    now: u64,
}

impl Model {
    fn place(&mut self, c: Cell, part: Option<Part>) {
        if self.parts.get(&c).copied() == part {
            return;
        }
        let gate = |p: Option<&Part>| matches!(p, Some(Part::Gate { .. } | Part::Source));
        let keep = gate(self.parts.get(&c)) && matches!(part, Some(Part::Gate { .. }));
        let level = if keep { self.out[&c] } else { 0 };
        self.queue.retain(|q| q.1 != c);
        for m in [&mut self.out, &mut self.goal, &mut self.sink] {
            m.remove(&c);
        }
        self.parts.remove(&c);
        let Some(part) = part else { return };
        self.parts.insert(c, part);
        match part {
            Part::Sink => drop(self.sink.insert(c, 0)),
            Part::Wire { .. } => {}
            _ => {
                self.out.insert(c, level);
                self.goal.insert(c, level);
            }
        }
    }

    fn net(&self, start: Cell) -> u8 {
        let kind = self.parts[&start];
        let (mut seen, mut stack, mut best) = (BTreeSet::from([start]), vec![start], 0);
        while let Some(c) = stack.pop() {
            for f in FACES {
                let n = add(c, f);
                match self.parts.get(&n) {
                    Some(p @ Part::Wire { .. }) if *p == kind => {
                        if seen.insert(n) {
                            stack.push(n);
                        }
                    }
                    Some(Part::Wire { .. }) | None => {}
                    Some(_) => best = best.max(self.given(n, c)),
                }
            }
        }
        best
    }

    /// `at` 上的件（线除外）给 `to` 格的强度。
    fn given(&self, at: Cell, to: Cell) -> u8 {
        match self.parts.get(&at) {
            Some(Part::Source) => self.out[&at],
            Some(Part::Gate { dir, .. }) if dir.from(at) == to => self.out[&at],
            _ => 0,
        }
    }

    fn seen_from(&self, at: Cell, to: Cell) -> u8 {
        match self.parts.get(&at) {
            Some(Part::Wire { .. }) => self.net(at),
            _ => self.given(at, to),
        }
    }

    fn step(&mut self) -> Vec<Change> {
        for (t, c, v) in std::mem::take(&mut self.queue) {
            if t == self.now {
                self.out.insert(c, v);
            } else {
                self.queue.push((t, c, v));
            }
        }
        let mut changes = Vec::new();
        for (&c, &part) in &self.parts {
            match part {
                Part::Gate { op, dir, delay } => {
                    let [a, l, r] = [2, 3, 1].map(|q| self.seen_from(dir.turned(q).from(c), c));
                    let held = self.goal[&c];
                    let v = op.eval(a, l, r, held);
                    if v != held {
                        self.goal.insert(c, v);
                        self.queue.push((self.now + u64::from(delay), c, v));
                    }
                }
                Part::Sink => {
                    let new = FACES.iter().map(|&f| self.seen_from(add(c, f), c)).max();
                    let (old, new) = (self.sink[&c], new.unwrap_or(0));
                    if old != new {
                        changes.push(Change { cell: c, old, new });
                    }
                }
                _ => {}
            }
        }
        for c in &changes {
            self.sink.insert(c.cell, c.new);
        }
        self.now += 1;
        changes
    }

    fn level(&self, c: Cell) -> u8 {
        match self.parts.get(&c) {
            None => 0,
            Some(Part::Wire { .. }) => self.net(c),
            Some(Part::Sink) => self.sink[&c],
            Some(_) => self.out[&c],
        }
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    fn cell(&mut self, side: u64) -> Cell {
        [
            self.below(side) as i32 - 3,
            self.below(2) as i32 - 1,
            self.below(side) as i32 - 3,
        ]
    }

    fn part(&mut self) -> Option<Part> {
        Some(match self.below(12) {
            0 | 1 => return None,
            2..=5 => Part::Wire {
                color: self.below(2) as u8,
            },
            6 => Part::Source,
            7 => Part::Sink,
            _ => Part::Gate {
                op: Op::ALL[self.below(7) as usize],
                dir: Dir::ALL[self.below(4) as usize],
                delay: 1 + self.below(8) as u8,
            },
        })
    }
}

/// 自振电路：反相器的输出绕回背面，每步都翻转。
fn oscillator(at: Cell) -> Vec<(Cell, Part)> {
    let gate = Part::Gate {
        op: Op::Not,
        dir: Dir::East,
        delay: 1,
    };
    let ring = [[1, 0, 0], [1, 0, 1], [0, 0, 1], [-1, 0, 1], [-1, 0, 0]];
    let wires = ring.map(|d| (add(at, d), Part::Wire { color: 0 }));
    wires.into_iter().chain([(at, gate)]).collect()
}

fn run(seed: u64, side: u64, steps: u32, edits: u64) {
    let mut rng = Rng(seed);
    let (mut real, mut model) = (Circuit::new(), Model::default());
    let mut swept = false;
    // 中途撤掉自振电路，两种算法来回切换。
    let clocks: Vec<_> = (0..if side < 12 { 0 } else { 150 })
        .flat_map(|i| oscillator([100 + i % 15 * 4, 0, i / 15 * 4]))
        .collect();
    for step in 0..steps {
        let burst = if step == 0 {
            side * side
        } else {
            rng.below(edits + 1)
        };
        let edited_before: BTreeMap<Cell, u8> =
            model.parts.keys().map(|&c| (c, model.level(c))).collect();
        let mut batch = BTreeMap::new();
        for _ in 0..burst {
            batch.insert(rng.cell(side), rng.part());
        }
        match step {
            10 => batch.extend(clocks.iter().map(|&(c, p)| (c, Some(p)))),
            30 => batch.extend(clocks.iter().map(|&(c, _)| (c, None))),
            _ => {}
        }
        for (&c, &p) in &batch {
            real.place(c, p);
            model.place(c, p);
        }
        let sources: Vec<Cell> = model
            .parts
            .iter()
            .filter(|(_, p)| **p == Part::Source)
            .map(|(c, _)| *c)
            .collect();
        for c in sources {
            if rng.below(4) == 0 {
                let level = rng.below(16) as u8;
                assert!(real.set_source(c, level));
                model.out.insert(c, level);
            }
        }
        // 活动记录不进存档：读档后宿主本来就要重画。
        let reloaded = rng.below(9) == 0;
        if reloaded {
            let bytes = real.save();
            real = Circuit::load(&bytes).unwrap();
            assert_eq!(real.save(), bytes, "种子 {seed} 第 {step} 步存档往返");
        }
        assert_eq!(
            real.step(),
            model.step(),
            "种子 {seed} 第 {step} 步变化清单"
        );
        // 没被改过、强度变了的件必须出现在活动记录里。
        let seen: BTreeSet<Cell> = real.take_activity().iter().map(|a| a.cell).collect();
        for (c, p) in &model.parts {
            let moved = edited_before.get(c).is_some_and(|&v| v != model.level(*c));
            let wire = matches!(p, Part::Wire { .. });
            if moved && !wire && !reloaded && !batch.contains_key(c) {
                assert!(seen.contains(c), "种子 {seed} 第 {step} 步漏报 {c:?}");
            }
        }
        swept |= real.stats().sweeping;
        for (&c, &p) in &model.parts {
            assert_eq!(real.part(c), Some(p));
            assert_eq!(
                real.level(c),
                model.level(c),
                "种子 {seed} 第 {step} 步 {c:?} {p:?}"
            );
        }
        assert_eq!(real.parts().len(), model.parts.len());
    }
    assert_eq!(swept, side >= 12, "只有带自振电路的大图走全算");
    assert!(!real.stats().sweeping, "撤掉自振后回到按名单算");
}

#[test]
fn random_small_circuits_match_the_model() {
    for seed in 1..=300 {
        run(seed * 7919, 6, 60, 6);
    }
}

#[test]
fn random_large_circuits_match_the_model_in_both_modes() {
    for seed in 1..=6 {
        run(seed * 104_729, 16, 45, 30);
    }
}

#[test]
fn steady_flipping_is_reported_once_and_again_when_it_stops() {
    let mut c = Circuit::new();
    for (at, p) in oscillator([0, 0, 0]) {
        c.place(at, Some(p));
    }
    let run = |c: &mut Circuit| {
        for _ in 0..5 {
            c.step();
        }
        c.take_activity()
    };
    let gate = Activity {
        cell: [0, 0, 0],
        busy: true,
    };
    assert_eq!(run(&mut c), [gate]);
    assert_eq!(run(&mut c), []);
    c.place([-1, 0, 0], None);
    run(&mut c);
    let rest = run(&mut c);
    assert!(rest.iter().all(|a| !a.busy) && c.is_idle() && !c.has_activity());
}
