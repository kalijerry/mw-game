//! 从 `stained` 拆出：`ready_stained`、`draw_stained`。

use super::*;

impl VoxelRenderer {
    /// 近处阴影图要重画时备好图和绑定。范围里第一次有玻璃时才建图，建过就一直留着。
    pub(in super::super) fn ready_stained(&mut self, device: &Device) {
        if !self.casters[0].dirty {
            return;
        }
        let items = self.optical_media();
        let near = &self.casters[0];
        let Some(shadow) = self.shadow.as_mut() else {
            return;
        };
        let still = shadow.still.as_ref().unwrap_or(&shadow.view);
        let Some(lamps) = shadow.lamps.as_mut() else {
            return;
        };
        let stained = &mut lamps.stained;
        let kept = stained.drawn.take().map(|(texture, _)| texture);
        let fresh = kept.is_none();
        if fresh && !near.casters.has_frames() {
            return;
        }
        // 原点缓冲和静止的阴影图会换新，跟着重画重新绑一次。
        let mut bound: Vec<_> = [
            (0, self.origins.buffer()),
            (PLACE_BINDING, &self.spaces.rest),
            (MEDIA_BINDING, &stained.table),
        ]
        .map(|(binding, buffer)| BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        })
        .into();
        bound.push(BindGroupEntry {
            binding: STILL_BINDING,
            resource: BindingResource::TextureView(still),
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("stained light"),
            layout: &self.layouts.stained.group,
            entries: &bound,
        });
        stained.drawn = Some((
            kept.unwrap_or_else(|| [(); MAPS as usize].map(|()| map(device))),
            group,
        ));
        let table = media::Table {
            liquids: self.water.liquids.0,
            items,
        };
        self.queue.write_buffer(&stained.table, 0, bytes_of(&table));
        if fresh {
            stained.shown = storage(device, EDGE * EDGE);
            lamps.rebind(device, &self.layouts.lamps.maps);
        }
    }

    /// 跟着近处阴影图重画。玻璃没了也要清一遍。
    pub(in super::super) fn draw_stained(&self, encoder: &mut CommandEncoder, shadow: &Shadow) {
        let near = &self.casters[0];
        let stained = shadow.lamps.as_ref().map(|l| &l.stained);
        let (Some((stained, (maps, group))), Some(pipeline), Some(surfaces)) = (
            stained
                .filter(|_| near.dirty)
                .and_then(|s| Some((s, s.drawn.as_ref()?))),
            &self.pipelines.stained,
            self.surfaces.group(),
        ) else {
            return;
        };
        let views = maps.each_ref().map(|m| m.create_view(&Default::default()));
        let attachments: Vec<_> = views
            .iter()
            .zip(OPEN)
            .map(|(view, open)| {
                Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(open),
                        store: StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("stained light"),
            color_attachments: &attachments,
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, surfaces, &[]);
        pass.set_bind_group(2, group, &[]);
        near.casters
            .record_frames(&mut pass, &self.translucent_arena);
        drop(pass);
        // 两张在缓冲里一前一后。
        for (k, map) in (0..).zip(maps) {
            let to = TexelCopyBufferInfo {
                buffer: &stained.shown,
                layout: TexelCopyBufferLayout {
                    offset: k * u64::from(EDGE * EDGE * TEXEL),
                    bytes_per_row: Some(EDGE * TEXEL),
                    rows_per_image: None,
                },
            };
            encoder.copy_texture_to_buffer(map.as_image_copy(), to, map.size());
        }
    }
}
