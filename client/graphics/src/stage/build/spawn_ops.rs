//! 从 `build` 拆出：`spawn`、`build`、`general` 等。

use super::*;

/// 开始编译；`linear` 表示输入是线性亮度，结果从返回的接收端取。
pub(super) fn spawn(
    device: &Device,
    queue: &Queue,
    (source, method, linear): (&Source, Method, bool),
    external: Option<UpscalerFactory>,
    recipe: Recipe,
) -> Receiver<Built> {
    let (send, receive) = std::sync::mpsc::channel();
    let (device, queue, source) = (device.clone(), queue.clone(), source.clone());
    let work = move || {
        // 渲染器可能已经关掉，或玩家又改了设置，没人收也没关系。
        let made = build(&device, &queue, (&source, method, linear), external, recipe);
        let _ = send.send(made);
    };
    // 线程开不出来时发送端随之丢掉，接收端会报“意外退出”。
    if let Err(e) = std::thread::Builder::new()
        .name("upscale pipelines".into())
        .spawn(work)
    {
        eprintln!("无法启动编译线程：{e}");
    }
    receive
}

pub(super) fn build(
    device: &Device,
    queue: &Queue,
    (source, method, linear): (&Source, Method, bool),
    external: Option<UpscalerFactory>,
    recipe: Recipe,
) -> Built {
    // 先试超分本身，不行就不必编译其余管线。
    let plugged = external.is_some();
    let (upscaler, method) = match external {
        Some(make) => {
            let general = general(device, queue, source, linear);
            (
                create_external(device, queue, &make, linear, general)?,
                method,
            )
        }
        None => upscale::create(device, queue, source, method, linear)?,
    };
    let (passes, motion) = crate::guarded(device, || {
        (recipe.passes.build(device, TEMPORAL), Motion::new(device))
    })?;
    let voxels = recipe
        .voxels
        .map(|(layouts, pack)| layouts.build(device, &pack, TEMPORAL))
        .transpose()?;
    let kit = Kit {
        passes,
        motion,
        upscaler,
        method,
        external: plugged,
    };
    Ok((kit, voxels))
}

/// 给宿主算法准备的通用超分；回退成别的算法不算。
pub(super) fn general(
    device: &Device,
    queue: &Queue,
    source: &Source,
    linear: bool,
) -> super::super::General {
    if let Some(why) = source.general_missing(device) {
        return Err(why.into());
    }
    match upscale::create(device, queue, source, Method::General, linear)? {
        (made, Method::General) => Ok(made),
        _ => Err("通用超分启用失败".into()),
    }
}

/// 宿主的算法：着色器或资源创建时显卡报的错都算它建不起来。
pub(super) fn create_external(
    device: &Device,
    queue: &Queue,
    make: &UpscalerFactory,
    linear: bool,
    general: super::super::General,
) -> Result<Box<dyn Upscaler>, String> {
    crate::guarded(device, || make(device, queue, linear, general))?
}
