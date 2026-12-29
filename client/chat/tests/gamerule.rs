//! `/gamerule` 客户端解析、校验与 Tab 补全测试。

use mw_chat::{parse, suggest, Command};

#[test]
fn parses_valid_query_and_set_and_rejects_bad_rules_or_values() {
    assert_eq!(
        parse("/gamerule keepInventory"),
        Ok(Command::Gamerule {
            rule: "keepInventory".into(),
            value: None,
        })
    );
    assert_eq!(
        parse("/gamerule keepinventory true"),
        Ok(Command::Gamerule {
            rule: "keepInventory".into(),
            value: Some("true".into()),
        })
    );
    assert_eq!(
        parse("/gamerule playersSleepingPercentage 50"),
        Ok(Command::Gamerule {
            rule: "playersSleepingPercentage".into(),
            value: Some("50".into()),
        })
    );
    assert!(parse("/gamerule").is_err());
    assert!(parse("/gamerule noSuchRule").is_err());
    assert!(parse("/gamerule noSuchRule true").is_err());
    assert!(parse("/gamerule playersSleepingPercentage 101").is_err());
    assert!(parse("/gamerule keepInventory maybe").is_err());
    assert!(parse("/gamerule keepInventory true extra").is_err());
}

#[test]
fn tab_completes_all_rule_names_and_values() {
    let all = suggest("/gamerule ");
    assert_eq!(all.len(), 30);
    assert!(all.contains(&"/gamerule keepInventory".to_owned()));
    assert!(all.contains(&"/gamerule doDaylightCycle".to_owned()));
    assert!(all.contains(&"/gamerule locatorBar".to_owned()));

    assert_eq!(suggest("/gamerule doD"), vec!["/gamerule doDaylightCycle"]);
    assert_eq!(suggest("/gamerule dod"), vec!["/gamerule doDaylightCycle"]);
    assert_eq!(
        suggest("/gamerule keepInventory "),
        vec![
            "/gamerule keepInventory false",
            "/gamerule keepInventory true"
        ]
    );
    assert_eq!(
        suggest("/gamerule randomTickSpeed "),
        vec!["/gamerule randomTickSpeed 3"]
    );
    assert!(suggest("/gamerule unknownRule ").is_empty());
}
