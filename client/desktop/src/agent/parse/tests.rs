//! `parse` 的测试。

use super::*;
use serde_json::json;

#[test]
fn validates_blocks_and_find_limits() {
    assert!(parse_blocks(&json!({"min":[0,0,0],"max":[15,15,15]})).is_ok());
    assert!(parse_blocks(&json!({"min":[0,0,0],"max":[20,20,20]})).is_err());
    assert!(parse_blocks(&json!({"min":[5,0,0],"max":[1,0,0]})).is_err());
    assert!(parse_blocks(&json!({"center":[0,10,0],"radius":2})).is_ok());
    assert!(parse_find(&json!({"block":"base:stone","radius":32})).is_ok());
    assert!(parse_find(&json!({"block":"base:stone","radius":65})).is_err());
    assert!(parse_find(&json!({"block":""})).is_err());
}

#[test]
fn validates_look_and_act_commands() {
    assert!(parse_look(&json!({"yaw":0.0,"pitch":-0.1})).is_ok());
    assert!(parse_look(&json!({"at":[1,2,3]})).is_ok());
    assert!(parse_look(&json!({})).is_err());
    let act = parse_act(&json!({"forward":true,"pick":true,"slot":3,"seconds":0.5})).unwrap();
    assert!(act.forward && act.pick && act.slot == Some(3));
    assert!(parse_act(&json!({"slot":9})).is_err());
    assert!(parse_act(&json!({"seconds":-1})).is_err());
}
