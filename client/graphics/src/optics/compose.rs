//! 叠加光：半分辨率，各项各画各的加在一起。关着的项不建专用贴图也不画。
use super::frame::FrameBuffer;
use super::kit;
use super::point::Point;
use super::pyramid::Filters;
use super::star::Star;
use super::wide::Wide;
use crate::caps::{Channel, Channels};
use crate::lens::{LensGpu, LensInputs, LensPass};
use wgpu::*;

/// 结果比画面缩几倍。
const SHRINK: u32 = 2;
/// 鬼影的个数乘日月两个，同着色器。
const GHOSTS: u32 = 14;

struct Pipelines {
    flare: RenderPipeline,
    ghost: RenderPipeline,
    spots: RenderPipeline,
    halo: RenderPipeline,
    haze: RenderPipeline,
    dirt: RenderPipeline,
    grime: RenderPipeline,
    lift: RenderPipeline,
}

struct Output {
    size: [u32; 2],
    view: TextureView,
}

impl Output {
    /// 尺寸变了才重建。
    fn fit(slot: &mut Option<Self>, device: &Device, size: [u32; 2]) {
        if slot.as_ref().is_none_or(|t| t.size != size) {
            let view = kit::view(&kit::texture(device, size, 1, kit::HDR));
            *slot = Some(Self { size, view });
        }
    }
}

pub(super) struct Compose {
    frame: FrameBuffer,
    filters: Filters,
    draws: Pipelines,
    out: Option<Output>,
    /// 光斑、光环和星芒的中间图，和亮点图一样大。
    soft: Option<Output>,
    wide: Option<Wide>,
    star: Option<Star>,
    point: Option<Point>,
    /// 污渍遮罩和它的尺寸。
    mask: Option<([u32; 2], TextureView)>,
}

impl Compose {
    pub(super) fn new(device: &Device) -> Self {
        let sky = kit::module(device, kit::SKY);
        let spread = kit::module(device, kit::SPREAD);
        let dirt = kit::module(device, kit::DIRT);
        let pyramid = kit::module(device, kit::PYRAMID);
        let add =
            |module, stages, format| kit::pipeline(device, module, stages, format, kit::Mix::Add);
        Self {
            frame: FrameBuffer::new(device),
            filters: Filters::new(device, &pyramid),
            draws: Pipelines {
                flare: add(&sky, ("screen", "flare"), kit::HDR),
                ghost: add(&sky, ("ghost_quad", "ghost"), kit::HDR),
                spots: add(&spread, ("screen", "spots"), kit::HDR),
                halo: add(&spread, ("screen", "halo"), kit::HDR),
                haze: add(&spread, ("screen", "haze"), kit::HDR),
                dirt: add(&spread, ("screen", "dirt"), kit::HDR),
                grime: add(&dirt, ("screen", "grime"), kit::MONO),
                lift: add(&spread, ("screen", "lift"), kit::HDR),
            },
            out: None,
            soft: None,
            wide: None,
            star: None,
            point: None,
            mask: None,
        }
    }
}

impl LensPass for Compose {
    fn needs(&self) -> Channels {
        Channels::of(&[Channel::LinearColor])
    }

    fn record(&mut self, gpu: &mut LensGpu<'_>, inputs: &LensInputs<'_>) -> Option<TextureView> {
        let o = inputs.settings.optics;
        let color = inputs.color?;
        let full = color.texture().size();
        let full = [full.width, full.height];
        let size = kit::shrink(full, SHRINK);
        let device = gpu.device;

        let sky = inputs.visibility.as_ref();
        let flare = sky.filter(|_| o.flare > 0.);
        let ghosts = sky.filter(|_| o.ghosts > 0.);
        let bright = inputs.highlights.as_ref();
        let spots = bright.filter(|_| o.light_spots > 0.);
        let halo = bright.filter(|_| o.halo > 0.);
        let rays = bright.filter(|_| o.starburst > 0.);
        let haze = bright.filter(|_| o.haze_glare > 0.);
        let dirt = bright.filter(|_| o.dirt > 0.);
        let spread = o.point_spread > 0.;
        // 关掉的项把专用贴图还回去。
        if haze.is_none() && dirt.is_none() {
            self.wide = None;
        }
        if rays.is_none() {
            self.star = None;
        }
        if !spread {
            self.point = None;
        }
        if dirt.is_none() {
            self.mask = None;
        }
        let any = [flare, ghosts, spots, halo, rays, haze, dirt];
        if !spread && any.iter().all(Option::is_none) {
            self.out = None;
            self.soft = None;
            return None;
        }

        let low = spots.or(halo).or(rays).map(|source| {
            let texture = source.texture();
            [texture.width(), texture.height()]
        });
        match low {
            Some(low) => Output::fit(&mut self.soft, device, low),
            None => self.soft = None,
        }
        Output::fit(&mut self.out, device, size);
        let out = &self.out.as_ref()?.view;
        self.frame.write(gpu.queue, inputs, full, false);
        let frame = &self.frame.buffer;
        let exposure = self.frame.exposure(inputs);

        let wide = haze.or(dirt).map(|source| {
            let texture = source.texture();
            if self.wide.as_ref().is_none_or(|w| !w.fits(texture)) {
                self.wide = Some(Wide::new(device, texture));
            }
            let wide = self.wide.as_ref().expect("刚建好");
            wide.record(device, gpu.encoder, &self.filters, source)
        });
        if dirt.is_some() && self.mask.as_ref().is_none_or(|m| m.0 != size) {
            let view = kit::view(&kit::texture(device, size, 1, kit::MONO));
            let group = kit::bind(device, &self.draws.grime, &[(0, frame.as_entire_binding())]);
            kit::draw(gpu.encoder, &view, kit::CLEAR, &self.draws.grime, &group);
            self.mask = Some((size, view));
        }

        let sky_group = |pipeline, seen| {
            let entries = [
                (0, frame.as_entire_binding()),
                (3, BindingResource::TextureView(exposure)),
                (4, BindingResource::TextureView(seen)),
            ];
            kit::bind(device, pipeline, &entries)
        };
        let lit_group = |pipeline, source| {
            let entries = [
                (0, frame.as_entire_binding()),
                (1, BindingResource::Sampler(&self.filters.sampler)),
                (2, BindingResource::TextureView(source)),
            ];
            kit::bind(device, pipeline, &entries)
        };
        let d = &self.draws;
        let soft = self.soft.as_ref().map(|s| &s.view);
        if let Some(soft) = soft {
            let groups = [(&d.spots, spots), (&d.halo, halo)].map(|(pipeline, source)| {
                source.map(|source| (pipeline, lit_group(pipeline, source)))
            });
            {
                let mut pass = kit::pass(gpu.encoder, soft, kit::CLEAR);
                for (pipeline, group) in groups.iter().flatten() {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, group, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
            if let Some(source) = rays {
                let texture = source.texture();
                if self.star.as_ref().is_none_or(|s| !s.fits(texture)) {
                    self.star = Some(Star::new(device, texture));
                }
                let star = self.star.as_ref()?;
                let sampler = &self.filters.sampler;
                star.record(device, gpu.encoder, sampler, frame, source, soft);
            }
        }

        let mut draws: Vec<(&RenderPipeline, BindGroup, u32, u32)> = Vec::new();
        if let Some(seen) = flare {
            draws.push((&d.flare, sky_group(&d.flare, seen), 3, 1));
        }
        if let Some(seen) = ghosts {
            draws.push((&d.ghost, sky_group(&d.ghost, seen), 6, GHOSTS));
        }
        if let Some(soft) = soft {
            let entries = [
                (1, BindingResource::Sampler(&self.filters.sampler)),
                (2, BindingResource::TextureView(soft)),
            ];
            draws.push((&d.lift, kit::bind(device, &d.lift, &entries), 3, 1));
        }
        if let (Some(_), Some(source)) = (haze, wide) {
            draws.push((&d.haze, lit_group(&d.haze, source), 3, 1));
        }
        if let (Some(_), Some(source), Some((_, mask))) = (dirt, wide, &self.mask) {
            let group = kit::bind(
                device,
                &d.dirt,
                &[
                    (0, frame.as_entire_binding()),
                    (1, BindingResource::Sampler(&self.filters.sampler)),
                    (2, BindingResource::TextureView(source)),
                    (3, BindingResource::TextureView(exposure)),
                    (7, BindingResource::TextureView(mask)),
                ],
            );
            draws.push((&d.dirt, group, 3, 1));
        }
        {
            let mut pass = kit::pass(gpu.encoder, out, kit::CLEAR);
            for (pipeline, group, vertices, instances) in &draws {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..*vertices, 0..*instances);
            }
        }

        if spread {
            if self.point.as_ref().is_none_or(|p| !p.fits(full, size)) {
                self.point = Some(Point::new(device, full, size));
            }
            let point = self.point.as_ref()?;
            let views = (color, out);
            point.record(device, gpu.encoder, &self.filters, (frame, exposure), views);
        }
        Some(out.clone())
    }
}
