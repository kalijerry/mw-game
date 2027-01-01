//! 跨模块接线集成测试：命令日志、回放、检查点摘要、基准注册表、结果 JSON 与回退检测。

use mw_bench::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

struct StepClock(Vec<u64>, usize);
impl StepClock {
    fn new(deltas: &[u64]) -> Self {
        let (mut s, mut cur) = (Vec::with_capacity(deltas.len() * 2), 0u64);
        for &d in deltas {
            s.extend([cur, cur + d]);
            cur += d;
        }
        Self(s, 0)
    }
}
impl Clock for StepClock {
    fn now_ns(&mut self) -> u64 {
        let v = self.0[self.1];
        self.1 += 1;
        v
    }
}

#[derive(Default)]
struct Trace {
    at: u64,
    val: i64,
    log: Vec<(u64, u64, String)>,
    fail_adv: Option<u64>,
    fail_app: Option<&'static str>,
    fail_load: bool,
    corrupt: bool,
    offset: u64,
}
impl Replayable for Trace {
    fn advance_to(&mut self, at_ms: u64) -> Result<(), String> {
        if self.fail_adv == Some(at_ms) {
            return Err("adv".into());
        }
        self.at = at_ms;
        Ok(())
    }
    fn apply(&mut self, e: &LogEntry) -> Result<(), String> {
        if self.fail_app == Some(e.kind.as_str()) {
            return Err("app".into());
        }
        self.log.push((e.at_ms, e.seq, e.kind.clone()));
        match e.kind.as_str() {
            "press_on" => self.val += 10,
            "press_off" => self.val -= 1,
            "set" => self.val = *e.args.get("v").unwrap_or(&0),
            "mul" => self.val *= *e.args.get("k").unwrap_or(&1),
            _ => {}
        }
        Ok(())
    }
    fn observe(&self) -> Observation {
        let fields = BTreeMap::from([("v".into(), self.val)]);
        Observation {
            at_ms: self.at + self.offset,
            fields,
        }
    }
    fn save(&self) -> Vec<u8> {
        self.val.to_le_bytes().to_vec()
    }
    fn load(&mut self, b: &[u8]) -> Result<(), String> {
        if self.fail_load {
            return Err("load".into());
        }
        self.val = i64::from_le_bytes(b.try_into().map_err(|_| "len")?);
        self.val += i64::from(self.corrupt);
        Ok(())
    }
}

struct DC(&'static str, u64, Option<usize>);
struct DR(u64, Option<usize>, usize);
impl Runner for DR {
    fn run_once(&mut self) -> u64 {
        let flip = u64::from(self.1 == Some(self.2));
        self.2 += 1;
        self.0 ^ flip
    }
}
impl Case for DC {
    fn name(&self) -> &str {
        self.0
    }
    fn params(&self) -> Vec<(String, i64)> {
        vec![("c".into(), 2)]
    }
    fn setup(&self) -> Box<dyn Runner> {
        Box::new(DR(self.1, self.2, 0))
    }
}

fn cres(name: &str, ns: u64) -> CaseResult {
    let stats = stats(&[ns], None, 0).unwrap();
    CaseResult {
        name: name.into(),
        params: vec![("c".into(), 2)],
        digest: 0x0123_4567_89ab_cdef,
        stats,
    }
}
fn rc(warmup: u32, iters: u32, target_tps: Option<u64>, duration_ms: u64) -> RunConfig {
    RunConfig {
        warmup,
        iters,
        target_tps,
        duration_ms,
    }
}

#[test]
fn log_validation_and_power_rejections() {
    use LogError::*;
    let (p, fx) = (CommandLog::parse, CommandLog::from_fixture_commands);
    let h = json!({"format": LOG_FORMAT, "target": "t", "seed": 7});
    let hdr = |t: &str, s: Value| json!({"format": LOG_FORMAT, "target": t, "seed": s}).to_string();
    assert_eq!((p(""), p("{bad")), (Err(BadHeader), Err(BadHeader)));
    assert_eq!(p(&hdr("", json!(1))), Err(BadHeader));
    assert_eq!(p(&hdr("t", json!("s"))), Err(BadHeader));
    let mut extra = h.clone();
    extra["x"] = json!(2);
    assert_eq!(p(&extra.to_string()), Err(UnknownField(1)));
    let bk = format!("{h}\n{{\"at_ms\":1,\"seq\":1,\"kind\":\"\"}}\n");
    let ba = format!("{h}\n{{\"at_ms\":1,\"seq\":1,\"kind\":\"k\",\"args\":[]}}\n");
    assert_eq!((p(&bk), p(&ba)), (Err(BadLine(2)), Err(BadLine(2))));
    let ooo = fx(&[(10, 1, "press_on"), (9, 2, "press_off")]);
    assert_eq!(
        (ooo, fx(&[(10, 1, "")])),
        (Err(OutOfOrder(3)), Err(BadLine(2)))
    );
    let other = fx(&[(1, 1, "other")]).unwrap();
    assert_eq!(other.to_power_commands(), Err(BadLine(2)));
    let mut uns = fx(&[(5, 2, "press_on"), (5, 3, "press_off")]).unwrap();
    uns.entries[1].seq = 1;
    assert_eq!(uns.to_power_commands(), Err(OutOfOrder(3)));
}

#[test]
fn replay_rejections_and_midpoint_error() {
    use ReplayError::*;
    let log = CommandLog::from_fixture_commands(&[(10, 1, "press_on")]).unwrap();
    let chk = |f: fn(&mut Trace), l: &CommandLog, o: ReplayOpts, want: ReplayError| {
        let mut t = Trace::default();
        f(&mut t);
        assert_eq!(replay(&mut t, l, &[10], &o), Err(want));
    };
    let dflt = ReplayOpts::default();
    let every = |n| ReplayOpts {
        step: Stepping::Every(n),
        save_load_at: None,
    };
    let save = |at| ReplayOpts {
        step: Stepping::Direct,
        save_load_at: Some(at),
    };
    let tgt = |at_ms, m: &str| Target {
        at_ms,
        message: m.into(),
    };
    let tm = |want, got| TimeMismatch { want, got };
    let mut bad = log.clone();
    bad.entries[0].kind.clear();
    chk(|_| {}, &log, every(0), InvalidStep);
    chk(|_| {}, &bad, dflt, Log(LogError::BadLine(2)));
    chk(|t| t.at = 15, &log, dflt, tm(10, 15));
    chk(|t| t.offset = 1, &log, dflt, tm(10, 11));
    chk(|t| t.fail_adv = Some(6), &log, every(3), tgt(6, "adv"));
    chk(
        |t| t.fail_app = Some("press_on"),
        &log,
        dflt,
        tgt(10, "app"),
    );
    chk(|t| t.fail_load = true, &log, save(5), tgt(5, "load"));
    chk(|t| t.corrupt = true, &log, save(10), RestoreChanged(10));
}

#[test]
fn replay_same_tick_and_compare_edges() {
    let txt = concat!(
        "{\"format\":\"mw-game/command-log/v1\",\"seed\":3,\"target\":\"calc\"}\n",
        "{\"at_ms\":10,\"seq\":1,\"kind\":\"set\",\"args\":{\"v\":4}}\n",
        "{\"at_ms\":10,\"seq\":2,\"kind\":\"mul\",\"args\":{\"k\":3}}\n",
    );
    let log = CommandLog::parse(txt).unwrap();
    let mut t = Trace::default();
    let cps = replay(&mut t, &log, &[10, 0, 10], &ReplayOpts::default()).unwrap();
    assert_eq!(
        (cps.len(), cps[0].fields["v"], cps[1].fields["v"]),
        (2, 0, 12)
    );
    assert_eq!(t.log, vec![(10, 1, "set".into()), (10, 2, "mul".into())]);
    let lo = compare(&cps, &cps[..1]);
    assert_eq!((lo.len(), lo[0].at_ms, lo[0].right), (1, 10, 0));
    assert_eq!(lo[0].fields, vec![("v".into(), Some(12), None)]);
    let mut tam = cps.clone();
    tam[1].digest ^= 0xff;
    let diff = compare(&cps, &tam);
    assert_eq!((diff.len(), diff[0].left ^ diff[0].right), (1, 0xff));
    assert!(diff[0].fields.is_empty());
}

#[test]
fn digester_and_registry_wiring() {
    use BenchError::*;
    let (mut a, mut b) = (Digester::default(), Digester::new());
    a.str("ab").str("c").u64(1);
    b.str("a").str("bc").u64(1);
    assert_ne!(a.finish(), b.finish());
    let mut reg = Registry::new();
    for bad in ["", "/lead", "trail/", "no_slash"] {
        assert_eq!(
            reg.register(Box::new(DC(bad, 1, None))),
            Err(InvalidName(bad.into()))
        );
    }
    reg.register(Box::new(DC("sim/z-1_2", 0x10, None))).unwrap();
    reg.register(Box::new(DC("sim/a/sub", 0x20, Some(1))))
        .unwrap();
    let mut ec = StepClock::new(&[]);
    assert_eq!(
        reg.run_report("", &rc(1, 0, None, 0), &mut ec).errors,
        [EmptySamples]
    );
    assert_eq!(
        reg.run_report("", &rc(0, 1, Some(0), 0), &mut ec).errors,
        [InvalidRate]
    );
    let cfg = rc(2, 2, Some(10), 200);
    let mut clk = StepClock::new(&[120_000_000, 80_000_000]);
    let rep = reg.run_report("sim/", &cfg, &mut clk);
    let nd = Nondeterministic {
        name: "sim/a/sub".into(),
        iter: 1,
    };
    assert_eq!(rep.errors, [nd]);
    let s = &rep.results[0].stats;
    assert_eq!((rep.results[0].name.as_str(), s.n), ("sim/z-1_2", 2));
    assert_eq!(
        (s.peak_backlog_ns, s.end_backlog_ns, clk.1, ec.1),
        (20_000_000, 0, 4, 0)
    );
    assert!(reg.run_report("miss/", &cfg, &mut ec).results.is_empty());
}

#[test]
fn results_rejections_and_pipeline() {
    let meta = BTreeMap::from([("mode".into(), "wiring".into())]);
    let v: Value = serde_json::from_str(&to_json(&[cres("p/a", 100)], &meta)).unwrap();
    let chk = |f: fn(&mut Value)| {
        let mut x = v.clone();
        f(&mut x);
        assert_eq!(from_json(&x.to_string()), Err(BenchError::BadJson));
    };
    chk(|x| x["e"] = json!(1));
    chk(|x| {
        let i = x["results"][0].clone();
        x["results"].as_array_mut().unwrap().push(i);
    });
    chk(|x| x["results"][0]["digest"] = json!("abcd"));
    chk(|x| x["results"][0]["stats"]["n"] = json!(0));
    chk(|x| x["results"][0]["stats"]["mean_ns"] = json!(999));
    let cmds = [(10, 1, "press_on"), (25, 2, "press_off")];
    let log = CommandLog::from_fixture_commands(&cmds).unwrap();
    let opts = ReplayOpts {
        step: Stepping::Every(5),
        save_load_at: Some(15),
    };
    let cps = replay(&mut Trace::default(), &log, &[30], &opts).unwrap();
    let mut reg = Registry::new();
    for name in ["p/b", "p/a"] {
        reg.register(Box::new(DC(name, cps[0].digest, None)))
            .unwrap();
    }
    let mut clk = StepClock::new(&[120, 200]);
    let ran = reg.run("p/", &rc(0, 1, None, 0), &mut clk).unwrap();
    let (dm, dec) = from_json(&to_json(&ran, &meta)).unwrap();
    assert_eq!((dm, dec.clone()), (meta, ran));
    let base = [cres("p/b", 100), cres("p/a", 100), cres("p/only", 10)];
    let names: Vec<_> = regressions(&base, &dec, 100)
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert_eq!(names, ["p/a", "p/b"]);
    let rlen = |a, b, t| regressions(&[cres("p/z", a)], &[cres("p/z", b)], t).len();
    assert_eq!((rlen(0, 1, 500), rlen(50, 40, 0)), (1, 0));
}
