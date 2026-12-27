//! 两个代理入口使用相同的闭区间边界用例。

use super::{parse_blocks, Coord};
use serde_json::json;

#[test]
fn block_bounds_are_exact_or_rejected() {
    let bounds = parse_blocks(&json!({"center":[-4,0,1],"radius":7})).unwrap();
    assert_eq!(bounds.min, [-11, -7, -6]);
    assert_eq!(bounds.max, [3, 7, 8]);
    assert_eq!(
        parse_blocks(&json!({"center":[0,0,0]})).unwrap().max,
        [4; 3]
    );
    let (lo, hi) = (Coord::MIN, Coord::MAX);
    assert!(parse_blocks(&json!({"center":[lo,0,hi],"radius":0})).is_ok());
    assert!(parse_blocks(&json!({"min":[-8,-8,-8],"max":[7,7,7]})).is_ok());
    assert!(parse_blocks(&json!({"min":[0,0,0],"max":[4095,0,0]})).is_ok());
    for req in [
        json!({"center":[0,0,0],"radius":8}),
        json!({"center":[0,0,0],"radius":-1}),
        json!({"center":[0,0,0],"radius":1.5}),
        json!({"center":[0,0,0],"radius":null}),
        json!({"center":[0,0]}),
        json!({"center":[lo,0,0],"radius":1}),
        json!({"center":[0,hi,0],"radius":1}),
        json!({"min":[lo,0,0],"max":[hi,0,0]}),
        json!({"min":[1,0,0],"max":[0,0,0]}),
        json!({"min":[0,0,0],"max":[4096,0,0]}),
        json!({"min":[0,0,0],"max":[1,1,1],"radius":9}),
        json!({"center":[0,0,0],"min":[0,0,0]}),
    ] {
        assert!(parse_blocks(&req).is_err(), "{req}");
    }
}
