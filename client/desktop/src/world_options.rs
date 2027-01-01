//! 建档菜单和本地宿主之间的地形目录、建档请求转换。

use mw_local_host::NewWorldSpec;
use mw_ui::{LandscapeChoice, LandscapeSelection, WorldOptionsSelection};
use std::path::Path;

/// 从宿主的已校验定义提取显示信息。未指定目录时使用与新建世界相同的发现规则。
pub fn landscape_choices(root: Option<&Path>) -> Result<Vec<LandscapeChoice>, String> {
    let definitions = match root {
        Some(dir) => mw_local_host::discover_landscapes(dir)?,
        None => mw_local_host::default_landscapes()?,
    };
    Ok(definitions
        .into_iter()
        .map(|d| {
            let digest = d.digest();
            let source =
                d.id.split_once(':')
                    .expect("已校验的地形包标识")
                    .0
                    .to_owned();
            LandscapeChoice {
                selection: LandscapeSelection { id: d.id, digest },
                name: d.name,
                description: d.description,
                source,
                available: true,
            }
        })
        .collect())
}

/// 把界面请求交给权威编解码器，阻止固定地图悄悄替换玩家选中的地形。
pub fn with_world_options(
    mut spec: NewWorldSpec,
    preset: Option<&str>,
    options: Option<&WorldOptionsSelection>,
) -> Result<NewWorldSpec, String> {
    if let Some(opts) = options.filter(|o| !o.is_default()) {
        spec = spec.with_world_options_text(&opts.encode_text())?;
        let fixed = preset.is_some_and(|p| p != mw_play::FLAT_PRESET);
        if opts.landscape.is_some() && (fixed || spec.edition == mw_play::Edition::Sky) {
            return Err(mw_ui::i18n::tr("ui.title.landscape_fixed"));
        }
        if !fixed {
            if let Some(parsed) = &spec.world_options {
                spec.preset = parsed.preset_string();
            }
        }
    }
    if let Some(preset) = preset {
        if spec.preset == "standard" {
            spec.preset = preset.to_owned();
        }
    }
    Ok(spec)
}
