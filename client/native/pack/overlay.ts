// 宿主保留最后两次绘制，手持物使用独立深度，界面始终按屏幕像素合成。
import type {Renderer, View} from 'studio/renderer'
import {palm, handColor, widget, paint} from 'studio/shaders'

export function finish(g: Renderer, frame: View<'buffer'>, image: View<'image'>,
                       depth: View<'image'>, extra: View<'buffer'>, mask: number,
                       coverage: View<'buffer'>, stats?: View<'buffer'>) {
    const hand = g.externalBuffer('hand', 1 << 20)
    const ui = g.externalBuffer('ui', 4 << 20)
    const atlas = g.externalBuffer('atlas', 8 << 20)
    const colors = [{view: image, load: 'load', blend: 'alpha'}] as const
    g.draw({mask, name: 'hand', vertex: g.bind(palm, {frame, hand}, {}),
        fragment: g.bind(handColor, {atlas, coverage, frame}, {}), vertices: 1 << 22,
        colors, depth: {view: depth}, indirect: g.slice(extra, 0, 16)})
    g.draw({mask, name: 'interface', vertex: g.bind(widget, {frame, ui}, {}),
        fragment: g.bind(paint, {atlas, coverage, frame}, {}), vertices: 1 << 24,
        colors, indirect: g.slice(extra, 16, 16)})
    return g.plan({display: {view: image}, ...(stats ? {stats: {view: stats, readback: true}} : {})},
        {timing: !!stats})
}
