//! 截图时打开高级镜头：`MW_OPTICS=all` 全开，或 `MW_OPTICS=flare,ghosts:0.5` 逐项给强度，不写数字是 1。
use mw_graphics::lens::{LensSettings, Optics};
use mw_graphics::Renderer;

/// 按环境变量换镜头设置，没写就不动。
pub(super) fn apply(gpu: &mut Renderer) -> Result<(), String> {
    let Ok(text) = std::env::var("MW_OPTICS") else {
        return Ok(());
    };
    let optics = read(&text)?;
    gpu.set_lens_settings(LensSettings {
        optics,
        ..gpu.lens_settings()
    });
    Ok(())
}

fn read(text: &str) -> Result<Optics, String> {
    let mut o = Optics::default();
    for part in text.split(',') {
        let (key, amount) = part.split_once(':').unwrap_or((part, "1"));
        let amount: f32 = amount
            .parse()
            .map_err(|_| format!("MW_OPTICS 的强度不是数：{part}"))?;
        let all = [
            ("flare", &mut o.flare),
            ("ghosts", &mut o.ghosts),
            ("light_spots", &mut o.light_spots),
            ("starburst", &mut o.starburst),
            ("halo", &mut o.halo),
            ("dirt", &mut o.dirt),
            ("haze_glare", &mut o.haze_glare),
            ("point_spread", &mut o.point_spread),
        ];
        let mut found = false;
        for (name, slot) in all {
            if key == name || key == "all" {
                *slot = amount;
                found = true;
            }
        }
        if !found {
            return Err(format!("MW_OPTICS 没有这一项：{key}"));
        }
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn strengths_are_read_per_item() {
        let o = read("all:0.5,flare,halo:0").unwrap();
        assert_eq!((o.flare, o.ghosts, o.halo), (1., 0.5, 0.));
        assert!(read("nothing").is_err());
        assert!(read("flare:x").is_err());
    }
}
