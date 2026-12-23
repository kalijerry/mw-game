//! 平稳生产的页攒着时间不记账：谁在什么时候来看、来改，都要和逐事件推进逐项相同。
use super::super::*;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn choose(_: usize, m: &Machine) -> Option<(Recipe, u64)> {
    // 策略可以看在制进度，所以它看到的也不能是旧的。
    let done = m.batches().first().map_or(0, |b| b.progress_ms);
    (m.input.count(ORE) >= 100).then(|| (stamp(), 1 + done % 3))
}

fn fresh(dice: &mut Dice, seq: u32) -> Machine {
    let mut m = machine(3, 1 + dice.roll(2), seq, 5_000);
    m.input
        .insert(ORE, [0, 100, 300, 3_000, 9_000][dice.roll(5)]);
    if seq >= 1_024 && dice.roll(10) == 0 {
        m = m.with_warmup(700);
    }
    m
}

#[test]
fn whoever_looks_or_edits_sees_the_exact_progress() {
    for seed in 1..=8 {
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed));
        let mut pair = [factory(90_000), factory(90_000)];
        let policy: Arc<OrderSelector> = Arc::new(choose);
        for seq in 0..1_200 {
            let m = fresh(&mut dice, seq);
            pair.iter_mut()
                .for_each(|f| assert!(f.plant.add_machine(m.clone()) > 0 || seq == 0));
        }
        let (mut now, mut probes) = (0, Vec::new());
        let mut gone = std::collections::BTreeSet::new();
        for step in 0..240 {
            let id = dice.roll(pair[0].plant.next_machine_id());
            let there = !gone.contains(&id);
            match dice.roll(17) {
                0 if there => {
                    let n = dice.roll(4) as u32 * 100;
                    for f in &mut pair {
                        f.plant.machine_mut(id).input.insert(ORE, n);
                    }
                }
                1 if there => {
                    gone.insert(id);
                    let [a, b] = pair.each_mut().map(|f| f.plant.remove_machine(id));
                    assert_eq!(a, b, "{seed} {step} 拆下的机器");
                }
                2 => {
                    let m = fresh(&mut dice, 2_000 + step);
                    pair.iter_mut()
                        .for_each(|f| assert!(f.plant.add_machine(m.clone()) > 0));
                }
                3 => {
                    let supply = [0, 9_000, 90_000, 90_000, 90_000][dice.roll(5)];
                    for f in &mut pair {
                        f.plant.grid_mut().set_free_output(0, supply);
                    }
                }
                4 => {
                    let [a, b] = pair
                        .each_ref()
                        .map(|f| f.plant.production_snapshot(ORE, PLATE));
                    assert_eq!(a, b, "{seed} {step}");
                }
                // 探头会让它那一页不再攒时间，留几页没有探头的。
                5 if id < 512 && there && probes.len() < 3 => {
                    probes.push(pair.each_ref().map(|f| f.machine_probe(id).unwrap()));
                }
                6 | 7 if there => {
                    let [a, b] = pair.each_ref().map(|f| f.plant.machine_state(id));
                    assert_eq!(a, b, "{seed} {step} 存档");
                    assert_eq!(*pair[0].plant.machine(id), *pair[1].plant.machine(id));
                }
                8 if there => {
                    let pick = |f: &Factory| f.sided_face(id, 5, None).unwrap();
                    let took = pair
                        .each_ref()
                        .map(|f| pick(f).write().unwrap().take_any(64));
                    assert_eq!(took[0], took[1], "{seed} {step} 取货");
                }
                10..=12 => {
                    // 从端口进料不经过机器写入口，空出的槽要靠策略当场看进度排单。
                    let ore = mw_logistics::Stack {
                        item: ORE,
                        count: 100,
                    };
                    for id in (id..pair[0].plant.next_machine_id()).step_by(7) {
                        if gone.contains(&id) {
                            continue;
                        }
                        for f in &pair {
                            let face = f.sided_face(id, 5, None).unwrap();
                            assert_eq!(face.write().unwrap().give(ore), 100);
                        }
                    }
                }
                9 if step % 5 == 0 => {
                    now += 30;
                    // 中途换一次推进方式，再换回来。
                    pair.iter_mut()
                        .for_each(|f| f.tick_with_orders(now, choose).unwrap());
                }
                _ => {}
            }
            now += [0, 1, 7, 50, 50, 50, 900][dice.roll(7)];
            let [reference, live] = &mut pair;
            reference.tick_with_orders(now, choose).unwrap();
            live.tick_indexed(now, &Reverse, &policy, |_| {}).unwrap();
            for [a, b] in &probes {
                assert_eq!(a.progress(), b.progress(), "{seed} {step} 探头");
            }
            if step % 16 == 15 {
                assert_eq!(reference.plant.flows(), live.plant.flows());
                for id in (0..reference.plant.next_machine_id()).filter(|i| !gone.contains(i)) {
                    let [a, b] = [&*reference, &*live].map(|f| f.plant.machine(id));
                    assert_eq!(*a, *b, "{seed} {step} 机器 {id}");
                }
            }
        }
    }
}

#[test]
fn the_order_policy_reads_progress_between_events() {
    let mut f = factory(100);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    let policy: Arc<OrderSelector> = Arc::new(move |_, m| {
        let done = m.batches().first().map(|b| b.progress_ms);
        log.lock().unwrap().extend(done);
        (m.input.count(ORE) >= 100).then(|| (stamp(), 1))
    });
    let mut m = machine(3, 2, 0, 1_000);
    m.input.insert(ORE, 100);
    f.plant.add_machine(m);
    for t in [0, 50, 100, 150] {
        f.tick_indexed(t, &Reverse, &policy, |_| {}).unwrap();
    }
    // 还空着一槽，推进前后各问一次策略，每次都该看到当时的进度。
    assert_eq!(*seen.lock().unwrap(), [0, 0, 50, 50, 100, 100, 150]);
}

#[test]
fn a_probe_reads_progress_between_events() {
    let mut f = factory(100);
    let policy: Arc<OrderSelector> = Arc::new(choose);
    let mut m = machine(3, 1, 0, 1_000);
    m.input.insert(ORE, 100);
    f.plant.add_machine(m);
    for t in [0, 50, 100, 150] {
        f.tick_indexed(t, &Reverse, &policy, |_| {}).unwrap();
    }
    let probe = f.machine_probe(0).unwrap();
    assert_eq!(probe.progress(), (150, 10_000));
    for t in [200, 250, 251] {
        f.tick_indexed(t, &Reverse, &policy, |_| {}).unwrap();
        assert_eq!(probe.progress(), (t as u32, 10_000));
    }
}

#[test]
fn a_boiler_that_started_cold_cools_after_a_power_cut() {
    let run = |watch: bool, online: bool| {
        let mut f = factory(100);
        let policy: Arc<OrderSelector> = Arc::new(choose);
        let mut m = machine(3, 1, 0, 1_000).with_warmup(100_000);
        m.input.insert(ORE, 300);
        f.plant.add_machine(m);
        let go = |f: &mut Factory, t| match online {
            true => f.tick_indexed(t, &Reverse, &policy, |_| {}).unwrap(),
            false => f.tick_with_orders(t, choose).unwrap(),
        };
        [0, 500, 1_000].into_iter().for_each(|t| go(&mut f, t));
        if watch {
            f.machine_probe(0).unwrap();
        }
        f.plant.grid_mut().set_free_output(0, 0);
        [1_000, 1_200, 1_400]
            .into_iter()
            .for_each(|t| go(&mut f, t));
        let warm = f.plant.machine(0).warm_ms();
        warm
    };
    // 烧热 1,000 毫秒，停 400 毫秒，降温速度是升温的一半。
    for (watch, online) in [(false, false), (false, true), (true, true)] {
        assert_eq!(run(watch, online), 800, "探头 {watch} 在线排产 {online}");
    }
}
