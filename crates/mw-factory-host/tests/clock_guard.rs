//! 工业时钟只接受有限、非负、不溢出的时间增量。

mod kit;
use kit::registry;
use mw_factory_host::Industry;

#[test]
fn industry_tick_guards_non_monotonic_and_overflow_dt() {
    let reg = registry();
    let mut ind = Industry::new(&reg).unwrap();
    let before = ind.now_ms();
    ind.tick(-1.0);
    ind.tick(f32::NAN);
    ind.tick(f32::INFINITY);
    ind.tick(f32::MAX);
    assert_eq!(ind.now_ms(), before);
}
