//! 稳定键与附加数据：第 2 版字节、第 1 版兼容与按编号访问。
use mw_drops::{Drops, Field};

struct Floor;
impl Field for Floor {
    fn solid(&self, c: [i32; 3]) -> bool {
        c[1] < 0
    }
    fn wet(&self, _: [i32; 3]) -> bool {
        false
    }
    fn flow(&self, _: [i32; 3]) -> [f32; 2] {
        [0.; 2]
    }
}

fn data(v: u8) -> Vec<(String, Vec<u8>)> {
    vec![("bag.color".into(), vec![v])]
}

#[test]
fn v2_round_trips_keys_and_data_while_v1_drops_them() {
    let mut d = Drops::new();
    let id = d
        .spawn_keyed([1., 1., 1.], [0.; 3], (3, "gear", &data(7)), 5, 0.)
        .unwrap();
    assert_eq!(id, 1, "编号从 1 起，0 留给新建");
    let mut back = Drops::new();
    back.restore(&d.to_bytes_v2()).unwrap();
    assert_eq!(back.get(1), d.get(1));
    let mut v1 = Drops::new();
    v1.restore(&d.to_bytes()).unwrap();
    let old = v1.get(1).unwrap();
    assert!(old.key.is_empty() && old.data.is_empty() && old.count == 5);
    let bytes = d.to_bytes_v2();
    for cut in 0..bytes.len() {
        assert!(Drops::new().restore(&bytes[..cut]).is_err());
    }
}

#[test]
fn only_identical_key_and_data_merge_and_ids_are_addressable() {
    let mut d = Drops::new();
    for (key, v) in [("gear", 1), ("gear", 2), ("gear", 1), ("rock", 1)] {
        d.spawn_keyed([1., 1., 1.], [0.; 3], (3, key, &data(v)), 2, 0.);
    }
    d.tick(0.1, &Floor, &|_| 64);
    let counts: Vec<u32> = d.iter().map(|x| x.count).collect();
    assert_eq!(counts.iter().sum::<u32>(), 8);
    assert_eq!(counts.len(), 3);
    assert_eq!(d.near([1., 1., 1.], 3.).len(), 3);
    assert!(d.near([50., 1., 1.], 1.).is_empty());
    let id = d.iter().next().unwrap().id;
    assert!(d.set_count(id, 0) && d.get(id).is_none());
    assert!(!d.set_count(id, 1));
}
