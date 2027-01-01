//! Integration tests verifying cross-module wiring inside `mw-settle`.

use mw_settle::{
    fast_forward, DecodeError, MergedNote, Note, NoteKind, NoteLog, Policy, Progress, Report,
    Scheduler, SettleError, Settleable, SteadyRun,
};

struct BatchBase {
    id: u32,
    now: u64,
    start: u64,
    period: u64,
    rem: u64,
    done_cnt: u64,
    dormant: bool,
    notes: Vec<Note>,
}

impl BatchBase {
    fn new(id: u32, start: u64, period: u64, rem: u64) -> Self {
        Self {
            id,
            now: start,
            start,
            period,
            rem,
            done_cnt: 0,
            dormant: false,
            notes: vec![],
        }
    }
    fn emit(&mut self, at: u64, kind: NoteKind, amount: u64) {
        self.notes.push(note(at, self.id, kind, self.id, amount));
    }
}

impl Settleable for BatchBase {
    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        (!self.dormant && self.rem > 0).then(|| now_ms.saturating_add(self.period))
    }
    fn advance_to(&mut self, to_ms: u64) {
        let elapsed = to_ms.saturating_sub(self.now);
        self.now = self.now.max(to_ms);
        if self.dormant || self.rem == 0 || elapsed < self.period {
            return;
        }
        self.rem -= 1;
        self.done_cnt += 1;
        let k = if self.rem == 0 {
            NoteKind::StoreEmpty
        } else {
            NoteKind::OrderDone
        };
        self.emit(to_ms, k, 1);
    }
    fn drain_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }
    fn steady_run(&self, _now_ms: u64) -> Option<SteadyRun> {
        (!self.dormant && self.rem >= 3).then_some(SteadyRun {
            period_ms: self.period,
            max_cycles: self.rem.saturating_sub(1),
        })
    }
    fn skip_steady(&mut self, run: SteadyRun, cycles: u64) {
        self.now += run.period_ms * cycles;
        self.rem -= cycles;
        self.done_cnt += cycles;
        self.emit(self.now, NoteKind::OrderDone, cycles);
    }
}

fn note(at_ms: u64, base: u32, kind: NoteKind, subject: u32, amount: u64) -> Note {
    Note {
        at_ms,
        base,
        kind,
        subject,
        amount,
    }
}

fn merged(subject: u32, first_ms: u64, last_ms: u64, count: u32, amount: u64) -> MergedNote {
    MergedNote {
        first_ms,
        last_ms,
        count,
        base: 1,
        kind: NoteKind::StoreFull,
        subject,
        amount,
    }
}

fn run_cluster(
    bases: &mut [BatchBase],
    policy: Policy,
    now_ms: u64,
    budget: u32,
    checkpoint: bool,
) -> (Vec<(u64, u64, bool)>, Report) {
    let (mut sched, mut log) = (Scheduler::new(), NoteLog::new());
    bases.iter().for_each(|b| sched.schedule(b.id, b.now));
    while let Some(next) = sched.next_due().filter(|&t| t <= now_ms) {
        for (id, _) in sched.pop_due(next) {
            let b = bases.iter_mut().find(|x| x.id == id).unwrap();
            let (target, sleep) = policy.settle_target(b.start, now_ms);
            let from = b.now;
            let p = fast_forward(b, from, target, budget).unwrap();
            assert_eq!(p.reached_ms, b.now);
            assert!(p.steps <= budget);
            log.extend(b.drain_notes());
            if checkpoint {
                assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
                log = NoteLog::decode(&log.encode()).unwrap();
                sched = Scheduler::decode(&sched.encode()).unwrap();
            }
            if !p.done {
                sched.schedule(b.id, p.reached_ms);
            } else if sleep && !b.dormant {
                b.dormant = true;
                log.push(note(p.reached_ms, b.id, NoteKind::Dormant, b.id, 0));
            }
        }
    }
    assert_eq!(Policy::decode(&policy.encode()).unwrap(), policy);
    (
        bases
            .iter()
            .map(|b| (b.now, b.done_cnt, b.dormant))
            .collect(),
        log.report(),
    )
}

#[test]
fn multi_base_scheduler_policy_and_notelog_match_with_checkpoints() {
    let policy = Policy {
        max_settle_ms: 10_000,
    };
    let make = || {
        vec![
            BatchBase::new(2, 0, 1_000, 20),
            BatchBase::new(1, 3_000, 1_000, 2),
            BatchBase::new(3, 5_000, 2_000, 10),
        ]
    };
    let (mut full_b, mut paged_b) = (make(), make());
    let (full_s, full_r) = run_cluster(&mut full_b, policy, 12_000, u32::MAX, false);
    let (paged_s, paged_r) = run_cluster(&mut paged_b, policy, 12_000, 1, true);
    assert_eq!((&full_s, &full_r), (&paged_s, &paged_r));
    assert_eq!(
        full_s,
        vec![(10_000, 10, true), (12_000, 2, false), (12_000, 3, false)]
    );
    assert!(full_r
        .notes
        .iter()
        .any(|n| (n.base, n.kind, n.first_ms) == (2, NoteKind::Dormant, 10_000)));
    assert!(full_r
        .notes
        .iter()
        .any(|n| (n.base, n.kind) == (1, NoteKind::StoreEmpty)));
}

#[test]
fn codec_tags_versions_and_unknown_fields_are_strictly_isolated() {
    let (mut s, mut log) = (Scheduler::new(), NoteLog::new());
    s.schedule(1, 100);
    log.push(note(10, 1, NoteKind::PowerBack, 7, 9));
    let p = Progress {
        reached_ms: 42,
        steps: 3,
        done: true,
    };
    let blobs = [
        p.encode(),
        Policy::default().encode(),
        s.encode(),
        log.encode(),
    ];
    for (i, bytes) in blobs.iter().enumerate() {
        for j in (0..4).filter(|&j| j != i) {
            let err = match j {
                0 => Progress::decode(bytes).err(),
                1 => Policy::decode(bytes).err(),
                2 => Scheduler::decode(bytes).err(),
                _ => Report::decode(bytes).err(),
            };
            assert_eq!(err, Some(DecodeError::Invalid));
        }
        for ver in [0u8, 2, 255] {
            let mut m = bytes.clone();
            m[0] = ver;
            assert_eq!(Progress::decode(&m), Err(DecodeError::Version));
            assert_eq!(Policy::decode(&m), Err(DecodeError::Version));
            assert_eq!(Scheduler::decode(&m), Err(DecodeError::Version));
            assert_eq!(Report::decode(&m), Err(DecodeError::Version));
        }
    }
    let p_x = b"\x01P{\"reached_ms\":1,\"steps\":1,\"done\":true,\"x\":0}";
    assert_eq!(Progress::decode(p_x), Err(DecodeError::Invalid));
    assert_eq!(
        Policy::decode(b"\x01D{\"max_settle_ms\":100,\"x\":1}"),
        Err(DecodeError::Invalid)
    );
    assert_eq!(
        Report::decode(b"\x01R{\"notes\":[],\"dropped\":0,\"x\":true}"),
        Err(DecodeError::Invalid)
    );
}

#[test]
fn report_decode_enforces_drop_window_and_timestamp_invariants() {
    let bad = [
        (vec![merged(1, 0, 0, 1, 1)], 1),
        ((0..65).map(|i| merged(i, 0, 0, 1, 1)).collect(), 0),
        (vec![merged(1, 10, 9, 2, 1)], 0),
        (vec![merged(1, 1, 2, 1, 1)], 0),
    ];
    for (notes, dropped) in bad {
        let rep = Report { notes, dropped };
        assert_eq!(Report::decode(&rep.encode()), Err(DecodeError::Invalid));
    }
    let mut notes: Vec<MergedNote> = (0..64).map(|i| merged(i, 0, 0, 1, 1)).collect();
    notes[32].subject = 31;
    let ok = Report {
        notes: notes.clone(),
        dropped: 5,
    };
    assert_eq!(Report::decode(&ok.encode()).unwrap(), ok);
    let adj = Report { notes, dropped: 0 };
    assert_eq!(Report::decode(&adj.encode()), Err(DecodeError::Invalid));
}

#[test]
fn notelog_orders_timestamps_and_saturates_count_and_amount() {
    let mut log = NoteLog::new();
    for at in [50, 10, 30] {
        log.push(note(at, 1, NoteKind::StoreFull, 9, 2));
    }
    let e = log.report().notes[0];
    assert_eq!((e.first_ms, e.last_ms, e.count, e.amount), (10, 50, 3, 6));
    let seed = Report {
        notes: vec![merged(9, 100, 200, u32::MAX, u64::MAX - 1)],
        dropped: 0,
    };
    let mut sat = NoteLog::decode(&seed.encode()).unwrap();
    sat.push(note(250, 1, NoteKind::StoreFull, 9, 5));
    let s = Report::decode(&sat.encode()).unwrap().notes[0];
    assert_eq!((s.count, s.amount, s.last_ms), (u32::MAX, u64::MAX, 250));
}

struct FailingStep {
    at_ms: u64,
    notes: Vec<Note>,
}

impl Settleable for FailingStep {
    fn next_event_ms(&self, now: u64) -> Option<u64> {
        Some(if now >= 10 { now } else { now + 10 })
    }
    fn advance_to(&mut self, to: u64) {
        self.at_ms = to;
        self.notes.push(note(to, 7, NoteKind::OrderLate, 1, 1));
    }
    fn drain_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }
}

#[test]
fn stuck_later_step_preserves_progress_and_scheduler_order_is_deterministic() {
    let mut t = FailingStep {
        at_ms: 0,
        notes: vec![],
    };
    assert_eq!(
        fast_forward(&mut t, 0, 50, 5),
        Err(SettleError::Stuck { at_ms: 10 })
    );
    assert_eq!(t.at_ms, 10);
    let mut log = NoteLog::new();
    log.extend(t.drain_notes());
    let n = log.report().notes[0];
    assert_eq!((n.first_ms, n.kind), (10, NoteKind::OrderLate));

    let (mut a, mut b) = (Scheduler::new(), Scheduler::new());
    b.schedule(2, 999);
    for (base, at) in [(3, 200), (1, 200), (4, 100), (2, 300)] {
        a.schedule(base, at);
    }
    for (base, at) in [(4, 100), (2, 300), (1, 200), (3, 200)] {
        b.schedule(base, at);
    }
    assert_eq!((a.encode(), a.next_due()), (b.encode(), Some(100)));
    assert_eq!(a.pop_due(200), vec![(4, 100), (1, 200), (3, 200)]);
    assert_eq!(b.pop_due(200), vec![(4, 100), (1, 200), (3, 200)]);
}
