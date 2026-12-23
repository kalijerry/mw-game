//! 仪式祭台场景进场后：认得出摆好的法阵，储量在涨。

mod served;

use served::{at, Served};

#[test]
fn the_altar_sees_its_circle_and_charges() {
    let trial = Served::trial("ritual");
    let altar = at(0, 1, -10);
    trial.frames(200);
    let page = trial.page(altar);
    let row = |key: &str| {
        let value = page
            .rows
            .iter()
            .find(|r| r.0 == key)
            .map(|r| format!("{:?}", r.1));
        value.expect(key)
    };
    assert!(
        row("altar_circle").contains("\"7\""),
        "{}",
        row("altar_circle")
    );
    assert!(
        !row("altar_charge").contains("\"0 / 0\""),
        "{}",
        row("altar_charge")
    );
    assert!(
        page.actions.iter().any(|a| a.key == "rite_irrigate"),
        "润泽仪式按钮"
    );
}
