//! 衣橱按层覆盖、关节拓扑、循环曲线和输入限额。

use super::*;
use serde_json::json;

fn scarf() -> Value {
    json!({
        "name":"飞巾", "style":"ranger",
        "joints":[
            {"name":"knot", "parent":"torso", "pivot":[0,52,5], "keys":[[0,0,0,5]]},
            {"name":"fold", "parent":"knot", "pivot":[0,51,6],
             "keys":[[0,0,0,0],[1,0,90,0],[2,0,0,360]],
             "spring":{"tip":[0,41,7],"frequency":3,"damping":0.6,"limit":30}}
        ],
        "parts":[{"name":"tail","parent":"fold","from":[-2,41,6],"to":[2,51,7],
            "faces":{"all":"accent","back":"coat"},"uv":[0,0,0.5,1],"glow":true}]
    })
}

#[test]
fn compiles_joint_indices_and_degree_keys() {
    let item = parse::outfit(&scarf()).unwrap();
    assert_eq!(item.style, Style::Ranger);
    assert!(!item.replace);
    assert_eq!(item.joints[0].parent, Anchor::Body(Bone::Torso));
    assert_eq!(item.joints[1].parent, Anchor::Joint(0));
    let fold = &item.joints[1];
    assert_eq!(fold.pivot, Vec3::new(0., 51., 6.));
    assert!((fold.keys[1].1 * Vec3::Z).abs_diff_eq(Vec3::X, 1e-5));
    let spring = fold.spring.unwrap();
    assert!((spring.limit - std::f32::consts::FRAC_PI_6).abs() < 1e-5);
    assert_eq!(item.parts[0].0, Anchor::Joint(1));
    let part = &item.parts[0].1;
    assert_eq!(part.bone, Bone::Torso);
    assert!(part.glow);
    assert_ne!(part.faces[4], part.faces[5]);
    assert_eq!(part.uv, Some([0., 0., 0.5, 1.]));
}

#[test]
fn only_valid_overrides_replace_lower_entries() {
    let mut book = FigureBook::default();
    let base = json!({"models":{"trail":scarf()}});
    assert!(book.add_wardrobe(&base.to_string()).is_empty());
    let first = book.outfit("trail").unwrap().clone();
    let top = json!({"format":1,"unit":40,"models":{
        "trail":{}, "other":scarf(), "smith":scarf(), "../":scarf()
    }});
    assert_eq!(book.add_wardrobe(&top.to_string()).len(), 3);
    assert!(Arc::ptr_eq(book.outfit("trail").unwrap(), &first));
    let ids: Vec<_> = book.outfits().map(|(id, _)| id).collect();
    assert_eq!(ids, ["other", "trail"]);

    let mut layer = base;
    let entry = &mut layer["models"]["trail"];
    entry["replace"] = json!(true);
    entry["parts"][0]["parent"] = json!("head");
    entry.as_object_mut().unwrap().remove("joints");
    assert!(book.add_wardrobe(&layer.to_string()).is_empty());
    let changed = book.outfit("trail").unwrap();
    assert!(changed.replace);
    assert!(changed.joints.is_empty());
    assert_eq!(changed.parts[0].0, Anchor::Body(Bone::Head));
}

#[test]
fn rejects_missing_parents_bad_geometry_and_invalid_curves() {
    for (path, value) in [
        ("/name", json!("\n")),
        ("/joints/0/name", json!("head")),
        ("/joints/0/parent", json!("fold")),
        ("/joints/1/name", json!("knot")),
        ("/joints/1/parent", json!("fold")),
        ("/joints/1/pivot", json!([0, 1e100, 0])),
        ("/joints/1/spring/frequency", json!(0)),
        ("/joints/1/spring/damping", json!(2)),
        ("/joints/1/spring/limit", json!(90)),
        ("/joints/1/spring/tip", json!([0, 51, 6])),
        ("/joints/1/keys/0/0", json!(-1)),
        ("/joints/1/keys/1/0", json!(0)),
        ("/joints/1/keys/2/0", json!(70)),
        ("/joints/1/keys/2/3", json!(90)),
        ("/joints/1/keys/1/3", json!(361)),
        ("/joints/1/keys", json!(vec![[0; 4]; 65])),
        ("/parts/0/parent", json!("missing")),
        ("/parts/0/to/2", json!(1e100)),
        ("/parts/0/from/0", json!(-161)),
        ("/parts/0/uv/2", json!(2)),
        ("/parts", json!([])),
        ("/parts", json!(vec![scarf()["parts"][0].clone(); 129])),
    ] {
        let mut entry = scarf();
        *entry.pointer_mut(path).unwrap() = value;
        assert!(parse::outfit(&entry).is_err(), "{path}");
    }
}

#[test]
fn rejects_oversized_files_without_replacing_the_wardrobe() {
    assert!(valid_id("tool_0-1"));
    assert!(!valid_id(""));
    assert!(!valid_id(&"a".repeat(49)));
    let mut book = FigureBook::default();
    let base = json!({"models":{"trail":scarf()}});
    assert!(book.add_wardrobe(&base.to_string()).is_empty());
    let old = book.outfit("trail").unwrap().clone();
    for invalid in [
        " ".repeat(MAX_WARDROBE_BYTES) + &base.to_string(),
        json!({"format":2,"models":{"trail":scarf()}}).to_string(),
        "invalid".to_string(),
    ] {
        assert_eq!(book.add_wardrobe(&invalid).len(), 1);
        assert!(Arc::ptr_eq(book.outfit("trail").unwrap(), &old));
    }
}

#[test]
fn a_full_wardrobe_still_accepts_overrides() {
    let mut book = FigureBook::default();
    let mut layer = json!({"models": {}});
    for i in 0..MAX_OUTFITS {
        layer["models"][format!("item_{i}")] = scarf();
    }
    assert!(book.add_wardrobe(&layer.to_string()).is_empty());
    let mut edit = json!({"models":{"extra":scarf(),"item_0":scarf()}});
    edit["models"]["item_0"]["name"] = json!("新装");
    assert_eq!(book.add_wardrobe(&edit.to_string()).len(), 1);
    assert!(book.outfit("extra").is_none());
    assert_eq!(book.outfit("item_0").unwrap().name, "新装");
    layer["models"]["extra"] = scarf();
    assert_eq!(book.add_wardrobe(&layer.to_string()).len(), 1);
    assert_eq!(book.outfit("item_0").unwrap().name, "新装");
}

#[test]
fn shared_outfits_match_only_the_active_pack_and_version() {
    let mut book = FigureBook::default();
    let layer = json!({"models":{"trail":scarf()}}).to_string();
    let base = OutfitIdentity {
        pack: "field_kit",
        id: "trail",
        version: "1.0.0",
    };
    assert!(book
        .add_pack_wardrobe(&layer, base.pack, Some(base.version))
        .is_empty());
    assert_eq!(book.outfit_identity("trail"), Some(base));
    assert!(Arc::ptr_eq(
        &book.remote_outfit(Some(base)).1.unwrap(),
        book.outfit("trail").unwrap(),
    ));
    for look in [
        None,
        Some(OutfitIdentity {
            pack: "camp",
            ..base
        }),
        Some(OutfitIdentity {
            version: "1.0.1",
            ..base
        }),
        Some(OutfitIdentity {
            id: "other",
            ..base
        }),
    ] {
        let (style, outfit) = book.remote_outfit(look);
        assert_eq!(style, Style::Smith);
        assert!(outfit.is_none());
    }

    let broken = json!({"models":{"trail":{}}}).to_string();
    assert_eq!(book.add_pack_wardrobe(&broken, "camp", Some("2")).len(), 1);
    assert_eq!(book.outfit_identity("trail"), Some(base));

    assert!(book.add_pack_wardrobe(&layer, "camp", Some("2")).is_empty());
    assert!(book.remote_outfit(Some(base)).1.is_none());
    assert_eq!(
        book.outfit_identity("trail"),
        Some(OutfitIdentity {
            pack: "camp",
            version: "2",
            ..base
        }),
    );
}

#[test]
fn private_and_unversioned_overrides_still_work_locally() {
    let mut book = FigureBook::default();
    let layer = json!({"models":{"trail":scarf()}}).to_string();
    for (pack, version) in [
        ("camp", None),
        ("camp", Some(".1")),
        ("camp", Some("1/2")),
        ("builtin", Some("1")),
        ("../camp", Some("1")),
    ] {
        assert!(book.add_pack_wardrobe(&layer, "camp", Some("1")).is_empty());
        let old = book.outfit("trail").unwrap().clone();
        assert!(book.add_pack_wardrobe(&layer, pack, version).is_empty());
        assert!(!Arc::ptr_eq(book.outfit("trail").unwrap(), &old));
        assert!(book.outfit_identity("trail").is_none());
    }
    assert!(book.add_pack_wardrobe(&layer, "camp", Some("1")).is_empty());
    assert!(book.add_wardrobe(&layer).is_empty());
    assert!(book.outfit("trail").is_some());
    assert!(book.outfit_identity("trail").is_none());

    let ranger = OutfitIdentity {
        pack: "builtin",
        id: "ranger",
        version: "1",
    };
    assert_eq!(book.outfit_identity("ranger"), Some(ranger));
    assert_eq!(book.remote_outfit(Some(ranger)).0, Style::Ranger);
    let wrong_version = OutfitIdentity {
        version: "2",
        ..ranger
    };
    assert_eq!(book.remote_outfit(Some(wrong_version)).0, Style::Smith);
}
