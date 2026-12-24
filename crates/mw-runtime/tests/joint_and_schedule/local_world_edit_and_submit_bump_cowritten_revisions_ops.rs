//! 从 `joint_and_schedule` 拆出：`local_world_edit_and_submit_bump_cowritten_revisions`、`guard_and_steady_contracts`。

use super::*;

#[test]
fn local_world_edit_and_submit_bump_cowritten_revisions() {
    const M: &str = "base:mill";
    const P: &str = "base:power";
    const L: &str = "base:belt";
    const O: &str = "base:other";
    #[derive(Default)]
    struct Plant(u64);
    impl LocalState for Plant {
        type Frame<'a> = ();
        type View = u64;
        fn hooks() -> Vec<Hook<Self>> {
            vec![
                Hook(M, Stage::Sim, |_, _, _| false),
                Hook(P, Stage::PreSim, |_, _, _| false),
                Hook(L, Stage::PostSim, |_, _, _| false),
                Hook(O, Stage::Sim, |_, _, _| false),
            ]
        }
        fn writes(id: &str) -> &'static [&'static str] {
            if id == M {
                &[P, L]
            } else {
                &[]
            }
        }
        fn command(&mut self, cmd: &RawCmd, _: u64) -> Result<Vec<u8>, String> {
            let [n] = cmd.payload.as_slice() else {
                return Err("负载错误".into());
            };
            self.0 += u64::from(*n);
            Ok(vec![*n])
        }
        fn view(&self, _: u64) -> u64 {
            self.0
        }
        fn save_domains(&mut self, _: &mut dyn StateStore) -> Vec<String> {
            Vec::new()
        }
    }
    let mut w = LocalWorld::new(Plant::default(), 0).unwrap();
    w.edit(M).unwrap().0 += 1;
    assert_eq!(
        [M, P, L, O].map(|k| w.revision(k)),
        [Some(1), Some(1), Some(1), Some(0)]
    );
    assert!(matches!(
        w.submit(raw(1, 1, M, vec![])),
        Err(CommandError::Rejected(_))
    ));
    assert_eq!([P, L].map(|k| w.revision(k)), [Some(1), Some(1)]);
    w.submit(raw(2, 1, M, vec![4])).unwrap();
    assert_eq!(
        [M, P, L, O].map(|k| w.revision(k)),
        [Some(2), Some(2), Some(2), Some(0)]
    );
}

#[test]
fn guard_and_steady_contracts() {
    let mut set = ModuleSet::new();
    set.add(Node::simple(A, 0, true))
        .add(Node::simple(B, 0, true));
    set.guard(|w, cmd| {
        if cmd.target == A && w.snapshot_of::<u64>(B).is_some_and(|(_, &v)| v > 0) {
            return Err("B 已激活".into());
        }
        Ok(())
    });
    let mut w = set.build(WorldConfig::default()).unwrap();
    let receipt = w.submit(raw(1, 0, A, vec![3])).unwrap();
    w.submit(raw(2, 0, B, vec![1])).unwrap();
    assert_eq!(w.submit(raw(1, 0, A, vec![3])), Ok(receipt));
    let before = w.digest();
    assert_eq!(
        w.submit(raw(3, 1, A, vec![5])),
        Err(CommandError::Rejected("B 已激活".into()))
    );
    assert_eq!(w.digest(), before);

    let lin = Node("base:lin", 0, Stage::Sim, &[], &[], false, true);
    let mut s1 = ModuleSet::new();
    s1.add(lin);
    let mut skipped = s1.build(WorldConfig::default()).unwrap();
    let mut stepped = s1.build(WorldConfig::default()).unwrap();
    let span = SteadySpan {
        period_ms: 50,
        max_cycles: 10,
    };
    assert_eq!(skipped.steady_span(), Some(span));
    let d0 = skipped.digest();
    assert!(!skipped.skip_steady(0) && !skipped.skip_steady(75) && !skipped.skip_steady(550));
    assert_eq!(skipped.digest(), d0);
    assert!(skipped.skip_steady(250));
    stepped.advance(250).unwrap();
    assert_eq!(skipped.digest(), stepped.digest());
    assert_eq!(skipped.snapshot_of::<u64>("base:lin"), Some((5, &5)));

    let mut joined = ModuleSet::new();
    joined.add(lin).add(Node::simple(B, 0, true));
    joined.coordinate("base:lin", B, |_: &mut Node, _: &mut Node, _| {
        (false, false)
    });
    assert_eq!(
        joined.build(WorldConfig::default()).unwrap().steady_span(),
        None
    );
}
