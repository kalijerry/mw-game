use mw_reactor::control_safety::{
    RodControl, SafetyAlarm, SafetyController, SafetyError, SafetyInputs, ScramReason,
    DEFAULT_THRESHOLDS,
};
use mw_reactor::power_fission_core::SPENT_ID;
use mw_reactor::power_fusion::FEED_IDS;
use mw_reactor::turbine_tiers::{CoilMaterial, RotorMaterial, TurbineTierSpec};
use mw_reactor::waste_pipeline::{
    can_carry, can_connect, convert_batch, error_text, lookup_conversion, PipeError, PipeKind,
    SubstanceKind, ISOTOPE_PRECURSOR_ID, WASTE_LIQUID_ID,
};

fn safe_input() -> SafetyInputs {
    SafetyInputs {
        coolant_ml: 5_000,
        temp_mheat: 1_000_000,
        waste_used_slots: 2,
        current_burnup_pct: 10,
    }
}

#[test]
fn rod_control_validates_and_scales_output() {
    assert_eq!(
        RodControl::new(101, 50),
        Err(SafetyError::PercentageOutOfRange)
    );
    assert_eq!(
        RodControl::new(20, 101),
        Err(SafetyError::PercentageOutOfRange)
    );

    let mut rod = RodControl::new(25, 80).unwrap();
    assert_eq!(rod.effective_output_permille(), 750);
    assert_eq!(rod.burnup_rate_permille(), 750);

    assert_eq!(
        rod.set_insertion(101),
        Err(SafetyError::PercentageOutOfRange)
    );
    rod.set_insertion(0).unwrap();
    assert_eq!(rod.effective_output_permille(), 1_000);

    assert!(!rod.apply_burnup_target(79));
    assert_eq!(rod.insertion_pct, 0);
    assert!(rod.apply_burnup_target(80));
    assert_eq!(rod.insertion_pct, 100);
    assert_eq!(rod.effective_output_permille(), 0);
    assert!(!rod.apply_burnup_target(95));
}

#[test]
fn safety_controller_warns_and_scrams_on_coolant_temp_and_waste() {
    let rod = RodControl::new(10, 90).unwrap();
    let mut ctrl = SafetyController::new(rod, DEFAULT_THRESHOLDS);

    let ok = ctrl.evaluate(safe_input());
    assert!(!ok.scrammed);
    assert_eq!(ok.alarm, SafetyAlarm::Normal);
    assert_eq!(ok.effective_output_permille, 900);
    assert_eq!(ctrl.alarm_text(), "运行正常");

    let mut warm = safe_input();
    warm.temp_mheat = DEFAULT_THRESHOLDS.warn_temp_mheat;
    let warn = ctrl.evaluate(warm);
    assert!(!warn.scrammed);
    assert_eq!(warn.alarm, SafetyAlarm::WarningHighTemp);
    assert!(ctrl.alarm_text().contains("堆温偏高"));

    let mut low_coolant = safe_input();
    low_coolant.coolant_ml = DEFAULT_THRESHOLDS.min_coolant_ml - 1;
    let tripped = ctrl.evaluate(low_coolant);
    assert!(tripped.scrammed);
    assert!(tripped.low_coolant);
    assert_eq!(tripped.alarm, SafetyAlarm::Scram(ScramReason::LowCoolant));
    assert_eq!(tripped.applied_insertion_pct, 100);
    assert_eq!(tripped.effective_output_permille, 0);
    assert!(ctrl.alarm_text().contains("冷却液不足"));

    // Remains latched even after conditions clear until explicitly reset.
    let latched = ctrl.evaluate(safe_input());
    assert!(latched.scrammed);
    assert_eq!(latched.effective_output_permille, 0);

    // Unsafe reset rejected.
    assert_eq!(ctrl.reset(warm, 20), Err(SafetyError::UnsafeToReset));
    // Valid reset succeeds.
    ctrl.reset(safe_input(), 20).unwrap();
    assert!(!ctrl.is_scrammed());
    assert_eq!(ctrl.rod.insertion_pct, 20);

    // Over-temperature scram.
    let mut hot = safe_input();
    hot.temp_mheat = DEFAULT_THRESHOLDS.scram_temp_mheat;
    let hot_report = ctrl.evaluate(hot);
    assert!(hot_report.scrammed);
    assert!(hot_report.over_temp);
    assert_eq!(
        hot_report.alarm,
        SafetyAlarm::Scram(ScramReason::OverTemperature)
    );

    ctrl.reset(safe_input(), 15).unwrap();

    // Waste-full scram.
    let mut full_waste = safe_input();
    full_waste.waste_used_slots = DEFAULT_THRESHOLDS.max_waste_slots;
    let waste_report = ctrl.evaluate(full_waste);
    assert!(waste_report.scrammed);
    assert!(waste_report.waste_full);
    assert_eq!(
        waste_report.alarm,
        SafetyAlarm::Scram(ScramReason::WasteFull)
    );
}

#[test]
fn safety_controller_auto_inserts_when_target_burnup_reached() {
    let rod = RodControl::new(0, 75).unwrap();
    let mut ctrl = SafetyController::new(rod, DEFAULT_THRESHOLDS);
    let mut input = safe_input();
    input.current_burnup_pct = 75;
    let report = ctrl.evaluate(input);
    assert!(!report.scrammed);
    assert!(report.burnup_target_reached);
    assert_eq!(report.applied_insertion_pct, 100);
    assert_eq!(report.effective_output_permille, 0);
}

#[test]
fn waste_pipeline_enforces_strict_isolation() {
    assert_eq!(can_connect(PipeKind::Normal, PipeKind::Normal), Ok(()));
    assert_eq!(
        can_connect(PipeKind::InsulatedWaste, PipeKind::InsulatedWaste),
        Ok(())
    );
    assert_eq!(
        can_connect(PipeKind::Normal, PipeKind::InsulatedWaste),
        Err(PipeError::MixedConnectionRejected)
    );
    assert_eq!(
        can_connect(PipeKind::InsulatedWaste, PipeKind::Normal),
        Err(PipeError::MixedConnectionRejected)
    );

    assert_eq!(can_carry(PipeKind::Normal, SubstanceKind::Coolant), Ok(()));
    assert_eq!(can_carry(PipeKind::Normal, SubstanceKind::Steam), Ok(()));
    assert_eq!(
        can_carry(PipeKind::Normal, SubstanceKind::FusionFeedA),
        Ok(())
    );
    assert_eq!(
        can_carry(PipeKind::InsulatedWaste, SubstanceKind::RadioactiveWaste),
        Ok(())
    );
    assert_eq!(
        can_carry(PipeKind::InsulatedWaste, SubstanceKind::DepletedFuel),
        Ok(())
    );

    assert_eq!(
        can_carry(PipeKind::Normal, SubstanceKind::RadioactiveWaste),
        Err(PipeError::WasteOnNormalPipe)
    );
    assert_eq!(
        can_carry(PipeKind::Normal, SubstanceKind::DepletedFuel),
        Err(PipeError::WasteOnNormalPipe)
    );
    assert_eq!(
        can_carry(PipeKind::InsulatedWaste, SubstanceKind::Water),
        Err(PipeError::NonWasteOnInsulatedPipe)
    );
    assert!(error_text(PipeError::MixedConnectionRejected).contains("混接"));
}

#[test]
fn waste_to_fusion_conversion_chain_is_deterministic() {
    assert!(lookup_conversion("base:unknown_item").is_none());
    assert!(convert_batch("base:unknown_item", 100).is_none());

    let step1 = convert_batch(SPENT_ID, 5).unwrap();
    assert_eq!(step1.batches, 2);
    assert_eq!(step1.consumed_input, 4);
    assert_eq!(step1.remainder_input, 1);
    assert_eq!(step1.produced_output, 2);
    assert_eq!(step1.recipe.output_id, ISOTOPE_PRECURSOR_ID);

    let step2 = convert_batch(ISOTOPE_PRECURSOR_ID, step1.produced_output).unwrap();
    assert_eq!(step2.batches, 2);
    assert_eq!(step2.produced_output, 200);
    assert_eq!(step2.recipe.output_id, FEED_IDS[0]);

    let step3 = convert_batch(WASTE_LIQUID_ID, 1_250).unwrap();
    assert_eq!(step3.batches, 2);
    assert_eq!(step3.consumed_input, 1_000);
    assert_eq!(step3.remainder_input, 250);
    assert_eq!(step3.produced_output, 200);
    assert_eq!(step3.recipe.output_id, FEED_IDS[1]);
}

#[test]
fn turbine_material_ladder_scales_rpm_efficiency_and_output() {
    let base = TurbineTierSpec::standard(RotorMaterial::Steel, CoilMaterial::Copper).evaluate(100);
    let mid =
        TurbineTierSpec::standard(RotorMaterial::TitaniumAlloy, CoilMaterial::Silver).evaluate(100);
    let top = TurbineTierSpec::standard(RotorMaterial::Superalloy, CoilMaterial::Superconductor)
        .evaluate(100);

    assert_eq!(base.rpm, 1_800);
    assert_eq!(base.thermal_efficiency_pct, 70);
    assert_eq!(mid.rpm, 2_400);
    assert_eq!(mid.thermal_efficiency_pct, 79);
    assert_eq!(top.rpm, 3_600);
    assert_eq!(top.thermal_efficiency_pct, 97);

    assert!(base.output_per_s < mid.output_per_s);
    assert!(mid.output_per_s < top.output_per_s);

    // Partial steam load scales RPM and output cleanly.
    let half =
        TurbineTierSpec::standard(RotorMaterial::TungstenCarbide, CoilMaterial::NiobiumAlloy)
            .evaluate(50);
    assert_eq!(half.rpm, 1_500);
    assert_eq!(half.max_rpm, 3_000);
    assert_eq!(half.steam_consumed_ml_per_s, 3_000);

    // Efficiency is capped at 100%.
    let capped = TurbineTierSpec::new(
        RotorMaterial::Superalloy,
        CoilMaterial::Superconductor,
        1000,
        90,
        500,
    )
    .evaluate(100);
    assert_eq!(capped.thermal_efficiency_pct, 100);

    let line = top.status_line();
    assert!(line.contains("高温合金转子"));
    assert!(line.contains("超导线圈"));
    assert!(line.contains("3600/3600 rpm"));
    assert!(line.contains("热效率 97%"));
}
