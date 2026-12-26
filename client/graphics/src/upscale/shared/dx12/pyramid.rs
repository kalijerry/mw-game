//! 只处理现有 FSR 亮度和着色变化两个金字塔。它们在一次调度内跨工作组读取第六层。
use wgpu::naga::{
    self, back::hlsl, front::spv, valid, AddressSpace, MemoryDecorations, ShaderStage,
};

pub(super) fn pyramid_hlsl(words: &[u32], inputs: u32) -> Result<String, String> {
    let mut module = spv::Frontend::new(words.iter().copied(), &spv::Options::default())
        .parse()
        .map_err(|e| e.to_string())?;
    if !matches!(module.entry_points.as_slice(), [entry] if entry.stage == ShaderStage::Compute
        && entry.name == "main" && entry.workgroup_size == [256, 1, 1])
    {
        return Err("金字塔的入口或工作组尺寸不匹配".into());
    }
    // Naga 29 只接受缓冲区的 Coherent。记下唯一的图像标记，在 HLSL 声明上还原。
    let mut mip = None;
    let mut counter = None;
    for (_, v) in module.global_variables.iter_mut() {
        if !v.memory_decorations.contains(MemoryDecorations::COHERENT) {
            continue;
        }
        let binding = v.binding.as_ref().ok_or("金字塔的一致性资源缺少绑定")?;
        match v.space {
            AddressSpace::Handle if mip.is_none() => {
                mip = Some(binding.binding);
                v.memory_decorations.remove(MemoryDecorations::COHERENT);
            }
            AddressSpace::Storage { .. } if counter.is_none() => counter = Some(binding.binding),
            _ => return Err("金字塔的一致性资源布局异常".into()),
        }
    }
    // wgpu 29 的 DX12 根签名按资源类别分别从 0 编号，包含未被使用的槽。
    // 两种布局均以 t0..tN 开头，随后为原子缓冲 u0 和贴图，最后是常量 b0。
    let (start, target) = match (inputs, counter, mip) {
        (2, Some(2), Some(9)) => (2, " : register(u7);"),
        (4, Some(4), Some(10)) => (4, " : register(u6);"),
        _ => return Err("无法识别金字塔的绑定布局".into()),
    };
    let mut opts = hlsl::Options {
        fake_missing_bindings: false,
        ..Default::default()
    };
    for binding in 0..=11 {
        let register = match binding {
            11 => 0,
            b if b < start => b,
            b => b - start,
        };
        opts.binding_map.insert(
            naga::ResourceBinding { group: 0, binding },
            hlsl::BindTarget {
                register,
                ..Default::default()
            },
        );
    }
    let caps = valid::Capabilities::default() | valid::Capabilities::MEMORY_DECORATION_COHERENT;
    let info = valid::Validator::new(valid::ValidationFlags::all(), caps)
        .validate(&module)
        .map_err(|e| format!("{e:?}"))?;
    let mut source = String::new();
    let pipe = hlsl::PipelineOptions {
        entry_point: Some((ShaderStage::Compute, "main".into())),
    };
    let reflection = hlsl::Writer::new(&mut source, &opts, &pipe)
        .write(&module, &info, None)
        .map_err(|e| format!("{e:?}"))?;
    if !matches!(reflection.entry_point_names.as_slice(), [Ok(name)] if name == "main")
        || !source.lines().any(|line| {
            line.starts_with("globallycoherent RWByteAddressBuffer ")
                && line.ends_with(" : register(u0);")
        })
    {
        return Err("金字塔入口或一致性缓冲声明不匹配".into());
    }
    let pos = source.find(target).ok_or("金字塔缺少第六层贴图")?;
    let line = source[..pos].rfind('\n').map_or(0, |i| i + 1);
    if !source[line..].starts_with("RWTexture2D<") {
        return Err("无法还原金字塔贴图的一致性声明".into());
    }
    source.insert_str(line, "globallycoherent ");
    Ok(source)
}
