//! Kept ways and counted reservations against the full recomputation.
use super::*;

struct Dice(u64);

impl Dice {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1);
        (self.0 >> 33) as u32 % n
    }
}

// The slow way: put every reservation into a copy of the chest.
fn copied_room(pipes: &Pipes, at: Cell, stack: Stack) -> u32 {
    let Some(mut chest) = pipes.chest(at).cloned() else {
        return 0;
    };
    for (_, p) in pipes.packets().filter(|(_, p)| p.destination == Some(at)) {
        assert_eq!(chest.give(p.stack), p.stack.count, "a promise fits");
    }
    chest.give(stack)
}

#[test]
fn kept_paths_and_counted_room_match_full_recomputation() {
    let (mut kept, mut cleared, mut full) = (0, 0, 0);
    for seed in 1..=400 {
        let mut d = Dice(seed);
        let cell = |d: &mut Dice| [d.next(6) as i32, d.next(6) as i32, 0];
        let mut pipes = Pipes::default();
        for _ in 0..80 {
            let ms = 100 * (1 + d.next(3));
            let packet = [2, 4, 8][d.next(3) as usize];
            pipes.install(
                cell(&mut d),
                Segment {
                    service_ms: ms,
                    packet,
                },
            );
        }
        for _ in 0..7 {
            let chest = Chest::new(1 + d.next(6) as usize, 8 + d.next(30));
            let chest = chest.with_unique_kind(d.next(4) == 0);
            let priority = (d.next(5) > 0).then(|| d.next(2));
            let _ = pipes.attach(cell(&mut d), chest, priority);
        }
        let mut reference = pipes.clone();
        for step in 0..300 {
            let (at, item) = (cell(&mut d), d.next(4));
            let (op, n) = (d.next(24), 1 + d.next(8));
            let ms = [0, 40, 40, 100][d.next(4) as usize];
            let mut answers = Vec::new();
            for (p, all) in [(&mut pipes, false), (&mut reference, true)] {
                let moving = |p: &Pipes| p.cargo.values().filter(|t| !t.route.is_empty()).count();
                let before = moving(p);
                let answer = match op {
                    0 => format!("{:?}", p.remove(at)),
                    1 | 2 => {
                        let segment = Segment {
                            service_ms: 100 * (1 + n % 3),
                            packet: n.max(2),
                        };
                        format!("{}", p.install(at, segment))
                    }
                    3 => p
                        .remove(at)
                        .map_or(String::new(), |r| format!("{:?}", p.restore(at, r))),
                    4 => format!("{}", p.recall(at)),
                    5 if n == 1 => p.detach(at).map_or(String::new(), |c| {
                        let free = c.space_for(item);
                        format!("{free} {:?}", p.attach(at, c, Some(1)))
                    }),
                    6..=8 => format!("{}", p.give(at, Stack { item, count: n })),
                    9..=12 => format!("{:?}", p.take(at, item, n)),
                    _ => format!("{:?}", p.send(at, item, n)),
                };
                if op < 4 && all {
                    p.cargo.values_mut().for_each(|t| t.route.clear());
                } else if op < 4 {
                    kept += moving(p);
                    cleared += before - moving(p).min(before);
                }
                p.advance(ms);
                answers.push(answer);
            }
            assert_eq!(answers[0], answers[1], "{seed} {step} {op}");
            assert_eq!(pipes, reference, "{seed} {step} {op}");
            for (&at, dock) in &pipes.docks {
                let count = 1 + dock.chest.stack_limit() * 5;
                let stack = Stack { item, count };
                let room = pipes.room(at, stack);
                assert_eq!(room, copied_room(&pipes, at, stack), "{seed} {step}");
                full += usize::from(room == 0);
            }
        }
    }
    assert!(
        kept > 1_000 && cleared > 80 && full > 500,
        "{kept} {cleared} {full}"
    );
}
