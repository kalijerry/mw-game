//! 机器中远两档自动简化（#7392）：用途字段解析、装饰件过滤、圆筒减棱与展开图保留单元测试。

use mw_scene::voxel::rig::crowd::{lod_solids, Tier};
use mw_scene::voxel::rig::{parse, Form, SolidUse};

#[test]
fn parses_solid_use_including_unknown_values() {
    let json = r#"{"m":{"size":[1,1,1],"groups":[{"solids":[
        {"box":[0,0,0,16,16,16],"tex":{"all":"a"},"use":"trim"},
        {"box":[0,0,0,2,16,2],"tex":{"all":"a"},"use":"climb"},
        {"box":[0,0,0,4,4,4],"tex":{"all":"a"},"use":"future_hint"},
        {"box":[2,2,2,14,14,14],"tex":{"all":"a"}}
    ]}]}}"#;
    let rigs = parse(json).unwrap();
    let solids = &rigs["m"].groups[0].solids;
    assert_eq!(solids[0].usage, Some(SolidUse::Trim));
    assert_eq!(solids[1].usage, Some(SolidUse::Climb));
    assert_eq!(solids[2].usage, Some(SolidUse::Other));
    assert_eq!(solids[3].usage, None);
}

#[test]
fn filters_small_trim_while_keeping_large_trim_and_glow_state() {
    let json = r#"{"m":{"size":[2,2,2],"groups":[
        {"solids":[
            {"box":[0,0,0,24,24,24],"tex":{"all":"a"}},
            {"box":[4,4,4,5,5,6],"tex":{"all":"a"},"use":"trim"},
            {"box":[0,0,0,2,10,16],"tex":{"all":"a"},"use":"trim"},
            {"box":[10,10,10,11,11,12],"tex":{"all":"a"},"use":"climb"}
        ]},
        {"when":["fault"],"solids":[
            {"box":[6,6,6,7,7,7],"tex":{"all":"a"},"glow":true,"use":"trim"}
        ]}
    ]}}"#;
    let rigs = parse(json).unwrap();
    let body = &rigs["m"].groups[0];
    assert_eq!(lod_solids(body, Tier::Mid).len(), 3);
    assert_eq!(lod_solids(body, Tier::Far).len(), 2);

    let fault = &rigs["m"].groups[1];
    for tier in [Tier::Mid, Tier::Far] {
        let kept = lod_solids(fault, tier);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].glow);
    }
}

#[test]
fn simplifies_drums_drops_hollow_at_far_and_preserves_skin_verbatim() {
    let json = r#"{"m":{"size":[2,2,2],"groups":[{"solids":[
        {"box":[0,0,0,20,20,20],"tex":{"all":"a"}},
        {"drum":{"axis":"y","at":[10,0,10],"radius":6,"hollow":4,"span":[0,12],"sides":16},"tex":{"all":"a"}},
        {"drum":{"axis":"x","at":[0,10,10],"radius":2,"hollow":1,"span":[0,16],"sides":12},"tex":{"all":"a"}},
        {"box":[0,0,0,1,1,1],"tex":{"all":"a"},"use":"trim",
         "skin":[{"t":"a","v":[[0,0,0,0,0],[1,0,0,32,0],[1,1,0,32,32],[0,1,0,0,32]]}]}
    ]}]}}"#;
    let rigs = parse(json).unwrap();
    let group = &rigs["m"].groups[0];

    let mid = lod_solids(group, Tier::Mid);
    assert_eq!(mid.len(), 4);
    assert!(matches!(mid[1].form, Form::Drum(d) if d.sides == 8 && d.hollow == 4.0));
    assert!(matches!(mid[2].form, Form::Drum(d) if d.sides == 6 && d.hollow == 0.0));
    assert_eq!(mid[3].skin.len(), 1);

    let far = lod_solids(group, Tier::Far);
    assert_eq!(far.len(), 2);
    assert_eq!(far[1].skin.len(), 1);
}

#[test]
fn rescues_far_hollow_drum_when_needed_for_silhouette_and_caps_sides() {
    let json = r#"{"m":{"size":[2,2,2],"groups":[{"solids":[
        {"box":[8,8,8,16,16,16],"tex":{"all":"a"}},
        {"drum":{"axis":"y","at":[12,0,12],"radius":10,"hollow":8,"span":[0,20],"sides":24},"tex":{"all":"a"}}
    ]}]}}"#;
    let rigs = parse(json).unwrap();
    let far = lod_solids(&rigs["m"].groups[0], Tier::Far);
    assert_eq!(far.len(), 2);
    assert!(matches!(far[1].form, Form::Drum(d) if d.sides == 4 && d.hollow == 0.0));
}
