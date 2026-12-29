use mw_controller::orchestrator::{
    export_template, import_template, CargoKind, RuleSet, TargetSpec, TransferRule,
    DEFAULT_IDLE_THRESHOLD, DEFAULT_MAX_BACKOFF_MULT,
};
use mw_filter::{Card, Cond, Join, Mode, Rule};

fn iron_rule() -> Rule {
    Rule {
        mode: Mode::White,
        join: Join::All,
        cards: vec![Card {
            not: false,
            cond: Cond::Item("iron_ore".into()),
        }],
    }
}

fn base_rule(id: &str, from: &str, targets: Vec<TargetSpec>) -> TransferRule {
    TransferRule {
        id: id.into(),
        enabled: true,
        source_label: from.into(),
        cargo: CargoKind::Item,
        filter: Some(iron_rule()),
        batch_limit: 50,
        source_keep: 0,
        targets,
        interval_ticks: 10,
        idle_threshold: DEFAULT_IDLE_THRESHOLD,
        max_backoff_mult: DEFAULT_MAX_BACKOFF_MULT,
    }
}

#[test]
fn template_round_trip_and_comments() {
    let mut fluid_rule = base_rule(
        "coolant",
        "tank_main",
        vec![TargetSpec {
            label: "heat_exchanger".into(),
            priority: 8,
            slot_cap: None,
            max_stock: Some(4000),
        }],
    );
    fluid_rule.cargo = CargoKind::Fluid;
    fluid_rule.filter = None;
    fluid_rule.batch_limit = 500;
    fluid_rule.source_keep = 1000;

    let item_rule = base_rule(
        "feed_ore",
        "ore_bin",
        vec![
            TargetSpec {
                label: "smelter_b".into(),
                priority: 5,
                slot_cap: None,
                max_stock: Some(32),
            },
            TargetSpec {
                label: "smelter_a".into(),
                priority: 10,
                slot_cap: Some(2),
                max_stock: Some(64),
            },
        ],
    );
    let original = RuleSet {
        rules: vec![item_rule, fluid_rule],
    };
    let text = export_template(&original).unwrap();
    let with_comment = format!("# 可分享工厂模板\n{text}\n# 结尾注释\n");
    let parsed = import_template(&with_comment).unwrap();
    let reexported = export_template(&parsed).unwrap();
    assert_eq!(text, reexported);
}

#[test]
fn template_rejects_invalid_and_coordinate_bound_inputs() {
    let bad_header = "wrong-v0\n";
    assert!(import_template(bad_header).is_err());

    let coord_label = "\
mw-orchestrator-v1
rule bad enabled=true cargo=item from=12,64,-30 batch=10 keep=0 every=10 idle=2 backoff=4
  to dst priority=1
";
    let err = import_template(coord_label).unwrap_err();
    assert!(err.message.contains("绝对世界坐标"), "{err}");

    let orphan_to = "\
mw-orchestrator-v1
  to dst priority=1
";
    assert_eq!(import_template(orphan_to).unwrap_err().line, 2);

    let duplicate_id = "\
mw-orchestrator-v1
rule dup enabled=true cargo=item from=a batch=10 keep=0 every=10 idle=2 backoff=4
  to b priority=1
rule dup enabled=true cargo=item from=c batch=10 keep=0 every=10 idle=2 backoff=4
  to d priority=1
";
    assert!(import_template(duplicate_id)
        .unwrap_err()
        .message
        .contains("重复"));

    let bad_filter = "\
mw-orchestrator-v1
rule f enabled=true cargo=item from=a batch=10 keep=0 every=10 idle=2 backoff=4 filter=invalid
  to b priority=1
";
    assert!(import_template(bad_filter).is_err());

    let zero_batch = "\
mw-orchestrator-v1
rule z enabled=true cargo=item from=a batch=0 keep=0 every=10 idle=2 backoff=4
  to b priority=1
";
    assert!(import_template(zero_batch).is_err());

    let missing_targets = "\
mw-orchestrator-v1
rule empty enabled=true cargo=item from=a batch=10 keep=0 every=10 idle=2 backoff=4
";
    assert!(import_template(missing_targets)
        .unwrap_err()
        .message
        .contains("至少需要一个目标标签"));

    let unknown_param = "\
mw-orchestrator-v1
rule unk enabled=true cargo=item from=a batch=10 keep=0 every=10 idle=2 backoff=4 foo=bar
  to b priority=1
";
    assert!(import_template(unknown_param)
        .unwrap_err()
        .message
        .contains("未知参数"));
}
