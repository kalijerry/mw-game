//! `mw-culture` 跨模块接线、编解码边界与规则校验集成测试。

mod common;

use mw_culture::bio_culture_vat::{
    incubation_cost, is_strain, residue_micro, tubes_done, vat_rules_from_entries, INCUBATE_MS,
    STRAINS,
};
use mw_culture::{
    atlas_rows, fit_percent, preview, Colony, Ctx, Done, JobKind, Lab, LabIo, LabRules, MutInput,
    Order, Preview, Ratio, StallReason, StallReport, SubmitErr, Target, Vat, VatIo, VatRules,
    VatStall, Want,
};
use mw_genome::{Dec, Enc, GeneBank, Space, ACC_UNIT};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

struct UnlimitedSpace;
impl Space for UnlimitedSpace {
    fn short_by(&self, _: &[(&str, u32)]) -> Vec<(String, u32)> {
        Vec::new()
    }
}

struct MockIo(u32, BTreeMap<String, u32>, UnlimitedSpace);
impl MockIo {
    fn new(power: u32, items: &[(&str, u32)]) -> Self {
        let stock = items.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect();
        Self(power, stock, UnlimitedSpace)
    }
    fn debit(&mut self, item: &str, n: u32) -> bool {
        let Some(v) = self.1.get_mut(item).filter(|v| **v >= n) else {
            return false;
        };
        *v -= n;
        true
    }
}
impl LabIo for MockIo {
    fn power_w(&self) -> u32 {
        self.0
    }
    fn space(&self) -> &dyn Space {
        &self.2
    }
    fn take(&mut self, item: &str, micro: u32) -> bool {
        self.debit(item, micro)
    }
    fn available(&self, item: &str) -> Option<u32> {
        self.1.get(item).copied()
    }
}
impl VatIo for MockIo {
    fn power_w(&self) -> u32 {
        self.0
    }
    fn region_temp(&self) -> u8 {
        2
    }
    fn nutrient_supplied(&self) -> bool {
        true
    }
    fn space(&self) -> &dyn Space {
        &self.2
    }
    fn have(&self, item: &str) -> u32 {
        self.1.get(item).copied().unwrap_or(0)
    }
    fn take(&mut self, item: &str, n: u32) -> bool {
        self.debit(item, n)
    }
}

fn minimal_vat_rules() -> Value {
    json!({
        "strains": [{"id": "base:strain_yeast", "optimal_temp": 2, "recipe": {
            "inputs": [["base:sugar", 2]], "outputs": [["base:ethanol", 1000]],
            "partial": "base:sugar", "duration_ms": 1000
        }}],
        "group_colony": 10, "colony_cap": 40,
        "base_power_w": 16, "shift_power_w": 8, "hand_time_x": 4
    })
}

fn lab_rules() -> LabRules {
    let raw = json!({"specs": [
        {"kind": "incubate", "duration_ms": 600_000, "power_w": 10, "inputs": [["base:puree", 4]]},
        {"kind": "sample", "duration_ms": 1000, "power_w": 5, "inputs": [["base:swab", 1]]},
        {"kind": "acclimate", "duration_ms": 1000, "power_w": 5, "inputs": [["base:serum", 1]], "steps": 2}
    ]});
    LabRules::from_json(&raw.to_string()).unwrap()
}

#[test]
fn incubate_output_wires_into_vat_with_mode_switch_and_skip() {
    let (schema, table, _, _) = common::bees();
    let bank = GeneBank::default();
    let ctx = Ctx {
        schema: &schema,
        bank: &bank,
        table: Some(&table),
        site: &common::Site,
    };
    let mut lab = Lab::new(JobKind::Incubate, 1, 7, 2);
    let strain_in = "base:strain_yeast".to_owned();
    lab.submit(Order::Incubate { strain: strain_in }, &ctx)
        .unwrap();
    let mut lio = MockIo::new(10, &[("base:puree", 4)]);
    let rep = lab.advance_to(INCUBATE_MS, &lab_rules(), &ctx, &mut lio);
    let Done::Strain(strain) = rep.done[0].1.clone() else {
        panic!("expected incubated strain");
    };
    assert!(is_strain(&strain));
    assert_eq!(tubes_done(0, INCUBATE_MS * 3), 3);
    assert_eq!(incubation_cost(2).puree_quarters, 8);
    assert_eq!(residue_micro(2), (120, 120));

    let vrules = VatRules::from_json(&minimal_vat_rules().to_string()).unwrap();
    let mut vat = Vat::new(false);
    assert_eq!(vat.remove_strain().unwrap_err(), "no strain");
    vat.inoculate(&strain, 1000).unwrap();
    assert!(vat.has_strain() && vat.inoculate(&strain, 2000).is_err());
    vat.skip_to(5000);
    assert_eq!(vat.colony(), 10);
    vat.set_target_temp(Some(99));
    let mut vio = MockIo::new(100, &[("base:sugar", 2)]);
    assert_eq!(vat.power_need(&vrules, &vio), 32);
    assert_eq!((fit_percent(2, 4), fit_percent(0, 3)), (Some(50), None));

    assert!(vat.advance_to(5500, &vrules, &mut vio).produced.is_empty());
    assert_eq!(vat.remove_strain().unwrap_err(), "batch in progress");
    vat.set_hand(true);
    assert_eq!(vat.power_need(&vrules, &vio), 0);
    let r2 = vat.advance_to(6000, &vrules, &mut vio);
    assert_eq!(r2.produced, vec![("base:sugar".into(), 1)]);
    assert!(matches!(r2.stall, Some(VatStall::Input { .. })));
    assert!(vat.advance_to(5999, &vrules, &mut vio).produced.is_empty());
    assert_eq!(vat.remainder(&strain, "base:ethanol"), 50_000);
    assert_eq!(vat.remove_strain().unwrap(), strain);
}

#[test]
fn lab_codec_round_trip_and_corruption_rejected() {
    let (schema, table, mother, _) = common::bees();
    let bank = GeneBank::default();
    let ctx = Ctx {
        schema: &schema,
        bank: &bank,
        table: Some(&table),
        site: &common::Site,
    };
    let rules = lab_rules();
    let mut lab = Lab::new(JobKind::Acclimate, 42, 99, 2);
    assert_eq!(
        lab.submit(
            Order::Sample {
                genome: mother.clone(),
                locus: 0
            },
            &ctx
        ),
        Err(SubmitErr::WrongDevice)
    );
    lab.submit(
        Order::Acclimate {
            genome: mother,
            locus: 2,
        },
        &ctx,
    )
    .unwrap();
    let mut io = MockIo::new(10, &[("base:serum", 4)]);
    let _ = lab.advance_to(1000, &rules, &ctx, &mut io);
    let mut e = Enc::default();
    lab.encode(&mut e);
    let bytes = e.finish();
    let mut restored = Lab::decode(&mut Dec::new(&bytes)).unwrap();
    assert_eq!((&restored, restored.queued()), (&lab, 1));
    let mut io2 = MockIo::new(10, &[("base:serum", 4)]);
    assert_eq!(
        lab.advance_to(2000, &rules, &ctx, &mut io),
        restored.advance_to(2000, &rules, &ctx, &mut io2)
    );

    let mut bad_ver = bytes.clone();
    bad_ver[0] = 2;
    assert!(Lab::decode(&mut Dec::new(&bad_ver)).is_err());
    let mut bad_kind = bytes;
    bad_kind[1] = 99;
    assert!(Lab::decode(&mut Dec::new(&bad_kind)).is_err());
    for (paid, n) in [(0u32, 2u32), (1, 0)] {
        let mut h = Enc::default();
        h.u8(1).u8(0).u64(1).u64(1).u32(1).u64(0).u64(0);
        h.u32(0).u32(paid).u64(0).u32(n);
        assert!(Lab::decode(&mut Dec::new(&h.finish())).is_err());
    }
}

#[test]
fn colony_and_vat_codec_reject_invalid_states() {
    let mut c = Colony::inoculated(100);
    c.advance_to(50, false, 40);
    assert_eq!(c.amount, 10);
    let mut e = Enc::default();
    c.encode(&mut e);
    assert_eq!(Colony::decode(&mut Dec::new(&e.finish())).unwrap(), c);

    let mut bad_colony = Enc::default();
    bad_colony.u8(1).u32(10).u64(0).u8(1).u64(30_000);
    assert!(Colony::decode(&mut Dec::new(&bad_colony.finish())).is_err());

    let v = Vat::new(false);
    let mut ve = Enc::default();
    v.encode(&mut ve);
    let vbytes = ve.finish();
    assert_eq!(Vat::decode(&mut Dec::new(&vbytes)).unwrap(), v);

    let mut bad_target = vbytes;
    bad_target[10] = 5;
    assert!(Vat::decode(&mut Dec::new(&bad_target)).is_err());

    let mut bad_acc = Enc::default();
    bad_acc.u8(1).u64(0).u8(0).u8(255).u8(0);
    Colony::inoculated(0).encode(&mut bad_acc);
    bad_acc.u8(0).u32(1).str("s").str("x").u32(ACC_UNIT as u32);
    assert!(Vat::decode(&mut Dec::new(&bad_acc.finish())).is_err());
}

#[test]
fn rules_validation_and_shard_loader_boundaries() {
    assert!(vat_rules_from_entries(&[]).is_err());
    assert!(STRAINS.iter().all(|s| is_strain(s)) && !is_strain("x"));
    let mut bad_vat = minimal_vat_rules();
    bad_vat["group_colony"] = json!(0);
    assert!(VatRules::from_json(&bad_vat.to_string()).is_err());
    let mut bad_partial = minimal_vat_rules();
    bad_partial["strains"][0]["recipe"]["partial"] = json!("missing");
    assert!(VatRules::from_json(&bad_partial.to_string()).is_err());

    let bad_dup = json!({"specs": [
        {"kind": "sample", "duration_ms": 1, "power_w": 1, "inputs": [["a", 1]]},
        {"kind": "sample", "duration_ms": 1, "power_w": 1, "inputs": [["a", 1]]}
    ]});
    let bad_steps = json!({"specs": [
        {"kind": "sample", "duration_ms": 1, "power_w": 1, "inputs": [["a", 1]], "steps": 2}
    ]});
    assert!(LabRules::from_json(&bad_dup.to_string()).is_err());
    assert!(LabRules::from_json(&bad_steps.to_string()).is_err());

    let mut vio = MockIo::new(0, &[]);
    let vrules = VatRules::from_json(&minimal_vat_rules().to_string()).unwrap();
    let stall = Vat::new(false).advance_to(10, &vrules, &mut vio).stall;
    assert_eq!(stall, Some(VatStall::NoStrain));
}

#[test]
fn preview_atlas_ratio_and_stall_report_wire_deterministically() {
    let (schema, table, mut mother, father) = common::bees();
    mother.identified = 0;
    let tgt = [Target {
        locus: 0,
        want: Want::Expressed(0),
    }];
    let mi = Some(MutInput {
        table: &table,
        site: &common::Site,
    });
    let got = preview(&schema, &mother, &father, &tgt, mi);
    assert_eq!(got, Preview::Locked(vec![0]));
    assert!(atlas_rows(&table, &schema, &mother, &father, &BTreeSet::new()).is_empty());

    assert_eq!(
        (Ratio::new(0, 5).tries(), Ratio::new(0, 5).basis_points()),
        (None, 0)
    );
    assert_eq!(Ratio::new(1, u128::MAX).tries(), Some(u64::MAX));
    assert_eq!(Ratio::new(5, 5).basis_points(), 10_000);

    let cap = StallReason::Capped {
        item: "x".into(),
        discarded: 3,
    };
    assert!(!StallReport::new(vec![cap]).eta_empty());
    let (item, missing) = ("a".to_owned(), 1);
    let report = StallReport::new(vec![
        StallReason::Space {
            item: item.clone(),
            missing,
        },
        StallReason::Supply { item, missing: 2 },
        StallReason::Power { have: 0, need: 10 },
        StallReason::NoIndividual,
    ]);
    assert_eq!(report.primary(), Some(&StallReason::NoIndividual));
    assert!(report.eta_empty());
    let ranks: Vec<u8> = report.all().iter().map(StallReason::rank).collect();
    assert_eq!(ranks, vec![1, 2, 4, 5]);
}
