#[allow(dead_code)]
mod common;
use common::{rule, Catalog};
use mw_steward::*;
use serde_json::{json, Value};

const DAY: u64 = 86_400_000;
const MIN_COOLDOWN: u64 = 60_000;

struct EmptyCatalog;
impl Recipes for EmptyCatalog {
    fn inputs(&self, _: &str) -> Option<Vec<String>> {
        None
    }
    fn outputs(&self, _: &str) -> Option<Vec<String>> {
        None
    }
}
struct SwappedCatalog;
impl Recipes for SwappedCatalog {
    fn inputs(&self, r: &str) -> Option<Vec<String>> {
        let s = if r == "gear" { "plate" } else { "gear" };
        matches!(r, "gear" | "plate").then(|| vec![s.into()])
    }
    fn outputs(&self, r: &str) -> Option<Vec<String>> {
        matches!(r, "gear" | "plate").then(|| vec![r.into()])
    }
}

fn encode_json(value: &Value) -> Vec<u8> {
    let mut bytes = vec![1u8];
    serde_json::to_writer(&mut bytes, value).unwrap();
    bytes
}

fn raw_state(engine: &Engine) -> Value {
    serde_json::from_slice(&engine.encode()[1..]).unwrap()
}

fn stock_obs(item: &str, amount: u64) -> Observation {
    let item = item.into();
    Observation::Stock { item, amount }
}

fn mutate_decode(base: &Value, f: impl FnOnce(&mut Value)) -> Result<Engine, RuleError> {
    let mut v = base.clone();
    f(&mut v);
    Engine::decode(&encode_json(&v))
}

#[test]
fn disabled_rules_participate_in_limits_recipes_and_cycles() {
    let off = |id, item, recipe| Rule {
        enabled: false,
        ..rule(id, item, recipe)
    };
    let (a, b, c) = (
        off(10, "gear", "gear"),
        off(20, "plate", "plate"),
        off(30, "ore", "ore_r"),
    );
    let cyc = RuleError::Cycle(vec![10, 20, 30]);
    assert_eq!(
        validate(&[a.clone(), b.clone()], &c, &Catalog),
        Err(cyc.clone())
    );
    assert_eq!(
        Engine::try_new(vec![c.clone(), a.clone(), b.clone()], &Catalog),
        Err(cyc.clone())
    );
    let raw = Engine::new(vec![a, b, c]).encode();
    assert!(Engine::decode(&raw).is_ok());
    assert_eq!(Engine::decode_checked(&raw, &Catalog), Err(cyc));

    let full: Vec<_> = (0..MAX_RULES_PER_BASE as u32)
        .map(|id| off(id, "gear", "gear"))
        .collect();
    assert_eq!(
        validate(&full, &off(99, "gear", "gear"), &Catalog),
        Err(RuleError::TooMany)
    );
    assert_eq!(
        Engine::try_new(vec![off(1, "gear", "missing")], &Catalog),
        Err(RuleError::UnknownRecipe("missing".into()))
    );
}

#[test]
fn engine_construction_is_order_independent_and_deterministic() {
    let r1 = Rule {
        base: 2,
        owner: 30,
        ..rule(3, "gear", "gear")
    };
    let r2 = Rule {
        base: 1,
        owner: 10,
        ..rule(1, "plate", "plate")
    };
    let r3 = Rule {
        base: 2,
        owner: 20,
        then: vec![
            Action::SetMachineEnabled {
                machine: 7,
                enabled: true,
            },
            Action::Notify,
        ],
        ..rule(2, "ore", "ore_r")
    };
    let mut fwd = Engine::try_new(vec![r1.clone(), r2.clone(), r3.clone()], &Catalog).unwrap();
    let mut rev = Engine::try_new(vec![r3, r1, r2], &Catalog).unwrap();
    assert_eq!(fwd.encode(), rev.encode());
    for e in [&mut fwd, &mut rev] {
        e.observe(1, stock_obs("plate", 10));
        e.observe(2, stock_obs("gear", 10));
        e.observe(2, stock_obs("ore", 10));
    }
    assert_eq!(fwd.step(0), rev.step(0));
    assert_eq!(fwd.encode(), rev.encode());
    assert_eq!(
        Engine::decode_checked(&fwd.encode(), &Catalog).unwrap(),
        rev
    );
}

#[test]
fn non_order_actions_ignore_empty_recipe_catalog() {
    let empty = Engine::try_new(vec![], &EmptyCatalog).unwrap();
    assert_eq!(
        Engine::decode_checked(&empty.encode(), &EmptyCatalog).unwrap(),
        empty
    );
    let notify = Rule {
        when: Cond::PowerLost,
        then: vec![
            Action::Notify,
            Action::SetMachineEnabled {
                machine: 1,
                enabled: false,
            },
        ],
        cooldown_ms: MIN_COOLDOWN,
        daily_budget: 1,
        ..rule(5, "unused", "unused")
    };
    let mut e = Engine::try_new(vec![notify], &EmptyCatalog).unwrap();
    e.observe(1, Observation::Power { lost: true });
    let out = e.step(0);
    assert_eq!(
        out.fires.iter().map(|f| f.rule).collect::<Vec<_>>(),
        vec![5]
    );
    assert!(out.skipped.is_empty());
    assert_eq!(
        e.step(MIN_COOLDOWN).skipped,
        vec![(5, Skip::BudgetExhausted)]
    );
    assert_eq!(
        Engine::decode_checked(&e.encode(), &EmptyCatalog).unwrap(),
        e
    );
}

#[test]
fn decode_rejects_corrupted_invariants_and_noncanonical_json() {
    let mut e = Engine::try_new(
        vec![rule(2, "gear", "gear"), rule(1, "gear", "gear")],
        &Catalog,
    )
    .unwrap();
    e.observe(1, stock_obs("gear", 10));
    e.step(0);
    let base = raw_state(&e);
    let check = |name, expected, f: fn(&mut Value)| {
        assert_eq!(mutate_decode(&base, f), Err(expected), "{name}");
    };
    check("unsorted", RuleError::InvalidState, |v| {
        v["records"].as_array_mut().unwrap().swap(0, 1)
    });
    check("dup_id", RuleError::DuplicateId, |v| {
        v["records"][1]["rule"]["id"] = json!(1)
    });
    check("bad_cd", RuleError::BadCooldown, |v| {
        v["records"][0]["rule"]["cooldown_ms"] = json!(MIN_COOLDOWN - 1)
    });
    check("bad_budget", RuleError::BadBudget, |v| {
        v["records"][0]["rule"]["daily_budget"] = json!(0)
    });
    check("no_act", RuleError::NoActions, |v| {
        v["records"][0]["rule"]["then"] = json!([])
    });
    check("too_many_act", RuleError::TooManyActions, |v| {
        v["records"][0]["rule"]["then"] = json!(vec![Action::Notify; 4])
    });
    check("extra_field", RuleError::InvalidState, |v| {
        v["extra"] = json!(true)
    });
    check("no_step", RuleError::InvalidState, |v| {
        v["last_step"] = Value::Null
    });
    check("future_fire", RuleError::InvalidState, |v| {
        v["records"][0]["last_fire"] = json!(5)
    });
    check("zero_today", RuleError::InvalidState, |v| {
        v["records"][0]["today"] = json!(0)
    });
    check("wrong_day", RuleError::InvalidState, |v| {
        v["last_step"] = json!(DAY)
    });
    check("early_report", RuleError::InvalidState, |v| {
        v["records"][0]["reported"] = json!(true)
    });
    check("bad_rate", RuleError::InvalidState, |v| {
        v["last_step"] = json!(10_000);
        v["records"][0]["last_fire"] = json!(10_000);
        v["records"][0]["today"] = json!(2);
    });
    let mut pretty = vec![1u8];
    serde_json::to_writer_pretty(&mut pretty, &base).unwrap();
    assert_eq!(Engine::decode(&pretty), Err(RuleError::InvalidState));
}

#[test]
fn decode_checked_revalidates_against_changed_catalog() {
    let e = Engine::try_new(
        vec![rule(1, "gear", "gear"), rule(2, "plate", "plate")],
        &Catalog,
    )
    .unwrap();
    let bytes = e.encode();
    assert_eq!(
        Engine::decode_checked(&bytes, &EmptyCatalog),
        Err(RuleError::UnknownRecipe("gear".into()))
    );
    assert_eq!(
        Engine::decode_checked(&bytes, &SwappedCatalog),
        Err(RuleError::Cycle(vec![1, 2]))
    );
}

fn fired_ids(e: &mut Engine, t: u64) -> Vec<u32> {
    e.step(t).fires.into_iter().map(|f| f.rule).collect()
}

#[test]
fn unobserved_and_extreme_stock_boundaries_hold_strictly() {
    let mk = |id, is_below, n| {
        let item = "gear".into();
        let when = if is_below {
            Cond::StockBelow { item, n }
        } else {
            Cond::StockAbove { item, n }
        };
        Rule {
            when,
            then: vec![Action::Notify],
            ..rule(id, "gear", "gear")
        }
    };
    let rules = vec![
        mk(1, true, 0),
        mk(2, false, u64::MAX),
        mk(3, true, 10),
        mk(4, false, 10),
    ];
    let mut e = Engine::try_new(rules, &Catalog).unwrap();
    assert!(fired_ids(&mut e, 0).is_empty());
    e.observe(1, stock_obs("gear", 10));
    assert!(fired_ids(&mut e, 1).is_empty());
    e.observe(1, stock_obs("gear", 0));
    assert_eq!(fired_ids(&mut e, 2), [3]);
    e.observe(1, stock_obs("gear", u64::MAX));
    assert_eq!(fired_ids(&mut e, 3), [4]);
}

#[test]
fn backward_step_and_paused_owner_preserve_budget_reporting() {
    let r = Rule {
        daily_budget: 1,
        ..rule(1, "gear", "gear")
    };
    let mut e = Engine::try_new(vec![r], &Catalog).unwrap();
    e.observe(1, stock_obs("gear", 5));
    assert_eq!(e.step(10).fires.len(), 1);
    let snap = e.encode();
    assert_eq!(e.step(5), StepOut::default());
    assert_eq!(e.encode(), snap);
    e.pause_owner(10);
    assert_eq!(e.step(10 + MIN_COOLDOWN), StepOut::default());
    e.resume_owner(10);
    assert_eq!(
        e.step(10 + MIN_COOLDOWN).skipped,
        vec![(1, Skip::BudgetExhausted)]
    );
    let mut resumed = Engine::decode_checked(&e.encode(), &Catalog).unwrap();
    assert_eq!(resumed.step(10 + 2 * MIN_COOLDOWN), StepOut::default());
    assert_eq!(resumed.step(DAY).fires.len(), 1);
}
