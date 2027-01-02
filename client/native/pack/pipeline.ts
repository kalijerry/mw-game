// 运行时仅按设备尺寸和池容量实例化。程序、工作顺序和着色器在构建时确定。
import {Renderer} from 'studio/renderer'
import {classify, lightTiles, shade, skyVertex, sky, terrain, caster, cutout, water} from 'studio/shaders'
import {finish} from './overlay.js'

export function pipeline(layers: 1 | 2, diagnostics = false, sample = false) {
    const mask = layers === 2 ? 3 : 0
    const g = new Renderer()
    const slots = 2048
    const screen = {width: 1280, height: 720, layers}
    const frame = g.externalBuffer('frame', 16 * 24)
    const objects = g.externalBuffer('objects', 80 * 2 * slots)
    const vertices = g.externalBuffer('vertices', 64 << 20)
    const indices = g.externalBuffer('indices', 32 << 20)
    const tiles = g.externalBuffer('tiles', 64 << 20)
    const solid = g.buffer('solid', slots * 20)
    const glass = g.buffer('glass', slots * 20)
    const sun = g.buffer('sun', slots * 20)
    const extra = g.buffer('extra', 64)
    const coverage = g.externalBuffer('coverage', 1 << 20)
    const lamps = g.externalBuffer('lamps', 1024)
    const lighting = g.buffer('lighting', 1 << 20)
    g.elements('visibility', g.bind(classify, {frame, objects, solid, glass, sun, extra, coverage, tableOut: lighting}, {}), slots)
    const horizon = g.buffer('horizon', 16, Array(4).fill(0x3f800000))
    const palette = g.buffer('palette', 16, sample ? undefined : Array(4).fill(0x3f800000))
    if (sample) {
        g.external({name: 'skyPalette', extension: {
            name: 'palette', manifest: 'sample/pass.json', contract: 1, configVersion: 1,
            views: {mode: 'independent', history: false, maxBatch: 1}
        }, bindings: [{ports: {palette: {view: palette, access: 'write'}}}]})
    }
    g.dispatch('visibleTiles', g.bind(lightTiles, {frame, coverage, lamps, palette, horizon, tableOut: lighting}, {}),
        {indirect: g.slice(extra, 32, 12), limit: [65535, 64, 1]})

    const depth = {format: 'depth32-float', semantic: 'depth'} as const
    const shadow = g.image('shadow', {...depth, width: 768, height: 768})
    const z = g.image('depth', {...screen, ...depth})
    const color = g.image('display', {...screen, format: 'rgba8-unorm', semantic: 'display'})
    const batch = {indices, vertices: 1 << 26, instances: slots * 2, drawCount: slots}
    const geometry = {frame, objects, vertices}
    g.draw({...batch, name: 'sunlight', indirect: sun, vertex: g.bind(caster, geometry, {}),
        fragment: g.bind(cutout, {tiles, frame}, {}), colors: [], depth: {view: shadow}})

    g.draw({name: 'sky', mask, vertex: g.bind(skyVertex, {frame, lighting, coverage}, {}),
        fragment: g.bind(sky, {frame, coverage}, {}), vertices: 6, instances: 1 << 23,
        indirect: g.slice(extra, 48, 16), colors: [{view: color}],
        depth: {view: z, clear: 0, compare: 'always'}})
    const vertex = g.bind(terrain, geometry, {})
    const surface = {tiles, frame, shadow, lamps, lighting, coverage}
    g.draw({...batch, mask, cull: 'back', name: 'terrain', indirect: solid, vertex, fragment: g.bind(shade, surface, {}),
        colors: [{view: color, load: 'load'}], depth: {view: z, load: 'load'}})
    g.draw({...batch, mask, name: 'transparent', indirect: glass, vertex, fragment: g.bind(water, surface, {}),
        colors: [{view: color, load: 'load', blend: 'alpha'}],
        depth: {view: z, load: 'load', write: false, compare: 'less-equal'}})

    return finish(g, frame, color, z, extra, mask, coverage, diagnostics ? g.slice(lighting, 0, 16) : undefined)
}
