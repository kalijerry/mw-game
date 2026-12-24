//! 从 `late_placement` 拆出：`chunk_access_writes`、`deposit_info_matches_the_reference`、`queries_ignore_how_the_rectangle_is_split`。

use super::*;

impl ChunkAccess for Writes {
    fn origin(&self) -> (i64, i64, i64) {
        let [x, y, z] = self.origin;
        (x, y, z)
    }
    fn get(&self, x: i64, y: i64, z: i64) -> Option<BlockId> {
        let p = [x, y, z];
        (0..3)
            .all(|i| (self.origin[i]..self.origin[i] + 16).contains(&p[i]))
            .then(|| *self.writes.get(&p).unwrap_or(&BlockId(0)))
    }
    fn set(&mut self, x: i64, y: i64, z: i64, id: BlockId) -> bool {
        let inside = self.get(x, y, z).is_some();
        if inside {
            self.writes.insert([x, y, z], id);
        }
        inside
    }
}

#[test]
fn deposit_info_matches_the_reference() {
    let tables = builtin_tables().unwrap();
    let mut n = 0;
    for c in fixture()["deposits"].as_array().unwrap() {
        let Some(want) = c["info"].as_array() else {
            continue;
        };
        let t = tables.iter().find(|t| t.region == c["region"]).unwrap();
        let r: Vec<i64> = c["rect"].as_array().unwrap().iter().map(int).collect();
        let got = deposits_in_rect(
            t,
            int(&c["seed"]),
            &Model("terrace"),
            [r[0], r[1], r[2], r[3]],
        )
        .unwrap();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(want) {
            let at = |v: &Value| [int(&v[0]), int(&v[1]), int(&v[2])];
            assert_eq!(g.center, at(&w["center"]));
            assert_eq!(g.root, at(&w["root"]));
            assert_eq!(g.main, w["main"].as_str().unwrap());
            assert_eq!(g.band, w["band"].as_str().unwrap());
            assert_eq!(g.remaining as i64, int(&w["remaining"]));
            let comp: Vec<(String, i64)> = w["comp"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap().to_owned(), int(&p[1])))
                .collect();
            let got: Vec<_> = g
                .comp
                .iter()
                .map(|(n, w)| (n.clone(), i64::from(*w)))
                .collect();
            assert_eq!(got, comp);
            n += 1;
        }
    }
    assert!(n > 30, "{n}");
}

#[test]
fn queries_ignore_how_the_rectangle_is_split() {
    let t = &builtin_tables().unwrap()[1];
    let h = Model("terrace");
    let all = deposits_in_rect(t, 3, &h, [-600, -600, 600, 600]).unwrap();
    let mut parts = deposits_in_rect(t, 3, &h, [-600, -600, 37, 600]).unwrap();
    parts.extend(deposits_in_rect(t, 3, &h, [38, -600, 600, 600]).unwrap());
    let key = |d: &mw_oredist::world_ore::DepositInfo| {
        (d.center[2].div_euclid(96), d.center[0].div_euclid(96))
    };
    parts.sort_by_key(key);
    let mut want = all.clone();
    want.sort_by_key(key);
    assert_eq!(parts, want);
    assert!(all.len() > 30);
}
