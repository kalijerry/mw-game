use super::*;
use mw_world::BlockRegistry;

#[test]
fn registers_unique_names() {
    let mut r = Registry::new();
    let p = Palette::register(&mut r).unwrap();
    assert_eq!(r.lookup("base:stone"), Some(p.stone));
    assert!(Palette::register(&mut r).is_err());
    assert!(!r.is_solid(p.water));
}

#[test]
fn grass_has_distinct_top_side_and_bottom_textures() {
    let mut r = Registry::new();
    let p = Palette::register(&mut r).unwrap();
    let t = r.def(p.grass).unwrap().textures;
    assert_ne!(t[2], t[0], "顶与侧不同");
    assert_ne!(t[3], t[0], "底与侧不同");
    assert_ne!(t[2], t[3], "顶与底不同");
    assert!([0, 1, 4, 5].iter().all(|&i| t[i] == t[0]));
    assert_eq!(
        r.def(p.dirt).unwrap().textures,
        [r.def(p.dirt).unwrap().textures[0]; 6]
    );
}
