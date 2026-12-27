//! 精细化工第一批：苯经硝化、分离、还原、磺化、偶合到染料。期望由规则独立写出。
//! 苯来自原油裂解，塔上的配方不进本包的可达性，这里核对链条前后接得上。

/// 每一步的主产物都是下一步的进料，四种颜色各有一步偶合。
#[test]
fn benzene_reaches_four_dyes_step_by_step() {
    let book = mw_content::station_book().unwrap();
    let makes = |input: &str, out: &str| {
        book.fluids().iter().any(|r| {
            r.fluids_in.iter().any(|(f, _)| f == input)
                && (r.fluids_out.iter().any(|(f, _)| f == out)
                    || r.items_out.iter().any(|(k, _)| k == out))
        })
    };
    for (from, to) in [
        ("benzene", "nitration_mix"),
        ("nitration_mix", "nitrobenzene"),
        ("nitrobenzene", "aniline"),
        ("aniline", "sulfonated_liquor"),
        ("aniline", "dye_yellow"),
        ("sulfonated_liquor", "dye_red"),
        ("sulfonated_liquor", "dye_orange"),
        ("aniline", "dye_blue"),
    ] {
        assert!(makes(from, to), "{from} 做不出 {to}");
    }
}

/// 分离硝化液时废酸一并出来，得有地方接。
#[test]
fn splitting_the_nitration_mix_returns_spent_acid() {
    let book = mw_content::station_book().unwrap();
    let split = (book.fluids().iter())
        .find(|r| r.fluids_out.iter().any(|(f, _)| f == "nitrobenzene"))
        .unwrap();
    assert!(split.fluids_out.iter().any(|(f, _)| f == "spent_acid"));
}
