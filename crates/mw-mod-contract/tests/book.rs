//! 自带清单读得出，会报的每一种进展都在任务书认的计数名里。

use mw_mod_contract::{builtin_book, Kind, SIGNALS};

#[test]
fn every_milestone_the_book_can_report_is_a_known_signal() {
    let book = builtin_book().unwrap();
    let mut want = vec!["signed", "sample", "batch", "swap", "crates"]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for c in book.contracts() {
        if c.kind == Kind::Project {
            want.extend((1..=c.phases.len()).map(|n| format!("phase:{}:{n}", c.id)));
        }
        want.push(format!("done:{}", c.id));
    }
    let want: Vec<String> = want.iter().map(|k| format!("contract:{k}")).collect();
    let mut have: Vec<&str> = SIGNALS.to_vec();
    have.sort_unstable();
    let mut sorted: Vec<&str> = want.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    assert_eq!(have, sorted);
}
