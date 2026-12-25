//! 自研神经修正超分（V1 / V2）的权重加载、工厂构造与热切换同步。

use mw_graphics::{Renderer, Upscaler, UpscalerFactory};
use mw_lab_neural::{Correct, TsrV2, Weights};
use mw_ui::settings::NeuralModel;
use std::sync::Arc;

fn weight_file(model: NeuralModel) -> &'static str {
    match model {
        NeuralModel::V1 => "models/correct.mwnn",
        NeuralModel::V2 => "models/correct-v2.mwnn",
    }
}

fn builtin_bytes(model: NeuralModel) -> &'static [u8] {
    match model {
        NeuralModel::V1 => mw_lab_neural::BUILTIN,
        NeuralModel::V2 => mw_lab_neural::BUILTIN_V2,
    }
}

/// 程序旁边有对应权重文件就用它，没有或读不了时回退到随程序编进来的内置权重。
pub(crate) fn weights(model: NeuralModel) -> Result<Weights, String> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(weight_file(model))));
    if let Some(path) = beside.filter(|p| p.is_file()) {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}：{e}", path.display()))?;
        return Weights::parse(&bytes);
    }
    Weights::parse(builtin_bytes(model))
}

/// 构造指定代际的神经修正超分工厂，供后台编译线程装配。
pub(crate) fn factory(model: NeuralModel) -> UpscalerFactory {
    Arc::new(move |device, queue, linear, general| {
        let loaded = weights(model)?;
        let made: Box<dyn Upscaler> = match model {
            NeuralModel::V1 => Box::new(Correct::new(device, queue, &loaded, linear, general)?),
            NeuralModel::V2 => {
                Box::new(TsrV2::new_correct(device, queue, &loaded, linear, general)?)
            }
        };
        Ok(made)
    })
}

/// 仅在目标模型变化时向渲染器装卸外部超分，避免每帧触发重编译。
pub(crate) fn sync(
    gpu: &mut Renderer,
    installed: &mut Option<NeuralModel>,
    desired: Option<NeuralModel>,
) -> bool {
    if *installed == desired {
        return false;
    }
    gpu.set_upscaler(desired.map(factory));
    *installed = desired;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_v1_and_v2_weights_parse_with_expected_arch() {
        let v1 = Weights::parse(builtin_bytes(NeuralModel::V1)).expect("内置 V1 权重应可解析");
        assert_eq!(v1.arch, mw_lab_neural::ARCH);

        let v2 = Weights::parse(builtin_bytes(NeuralModel::V2)).expect("内置 V2 权重应可解析");
        assert_eq!(v2.arch, mw_lab_neural::ARCH_V2_CORRECT);
    }
}
