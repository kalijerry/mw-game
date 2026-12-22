//! 在工作线程里编译时域超分要的管线。
use super::{Built, Kit, Recipe};
use crate::motion::Motion;
use crate::pipeline::Output;
use crate::targets::WIDE;
use crate::upscale;
use std::sync::mpsc::Receiver;
use wgpu::*;

/// 时域超分时场景颜色的格式。
pub(super) const TEMPORAL: Output = Output {
    format: WIDE,
    samples: 1,
};

/// 图形后端，以及输入是不是线性亮度。
type Input = (Backend, bool);

/// 在工作线程里编译，结果从返回的接收端取。
pub(super) fn spawn(
    device: &Device,
    queue: &Queue,
    input: Input,
    recipe: Recipe,
) -> Receiver<Built> {
    let (send, receive) = std::sync::mpsc::channel();
    let (device, queue) = (device.clone(), queue.clone());
    let work = move || {
        // 渲染器可能已经关掉，或玩家又改了设置，没人收也没关系。
        let _ = send.send(build(&device, &queue, input, recipe));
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

fn build(device: &Device, queue: &Queue, (backend, linear): Input, recipe: Recipe) -> Built {
    // 先试超分本身，不行就不必编译其余管线。
    let upscaler = upscale::create(device, queue, backend, linear)?;
    let scope = device.push_error_scope(ErrorFilter::Validation);
    let passes = recipe.passes.build(device, TEMPORAL);
    let motion = Motion::new(device);
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(e.to_string());
    }
    let voxels = recipe
        .voxels
        .map(|(layouts, pack)| layouts.build(device, &pack, TEMPORAL))
        .transpose()?;
    let kit = Kit {
        passes,
        motion,
        upscaler,
    };
    Ok((kit, voxels))
}
