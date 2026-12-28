//! 基因工业场景：终端和它的部件都摆上了。

mod served;

use mw_world::coord;
use served::Served;

#[test]
fn the_gene_trial_has_a_terminal_with_its_parts() {
    let trial = Served::trial("genes");
    let [fx, fy, fz] = trial.spawn();
    let seen = trial.stage(move |s| {
        let mut seen = std::collections::BTreeSet::new();
        for x in -6..=6 {
            for y in -2..=2 {
                for z in -6..=6 {
                    let at = [fx + coord(x), fy + coord(y), fz + coord(z)];
                    if let Some(name) = s.block(at).unwrap() {
                        seen.insert(name);
                    }
                }
            }
        }
        seen
    });
    for part in [
        "base:gene_bank_t2",
        "base:mutagen_chamber_t4",
        "base:template_writer_t4",
        "base:growth_vat_t5",
        "base:sampler_t2",
        "base:injector_t2",
        "base:acclimator_t3",
        "base:incubator_t2",
        "base:culture_vat_t3",
    ] {
        assert!(seen.contains(part), "缺 {part}：{seen:?}");
    }
}
