import {weather} from './weather.js'
import {reconstruct,interpolate} from './reconstruct.js'
import {Renderer, type View} from 'studio/renderer'
import {classify, lightTiles, lightCaster, rainCaster, rainVertex, streak, cutout, skyVertex, sky, materialVertex, material, paneVertex, transparent,
    clipped, clearTargets, clearStats, lightRaster, lightQuery, temporal, spatial, antialias, prepareSR, full, present, mirror, captureOnly,
    palm, handColor, widget, paint, highlights, radial, diffuseGlow, clearGlow, clearAir, inscatter} from 'studio/shaders'
import {quality as table} from './quality.js'

export function advanced(layers: 1 | 2, trace: boolean, sr=false, fg=false) {
    const g = new Renderer()
    const mask = layers === 2 ? 3 : 0
    const screen = {width: 1280, height: 720, layers}
    const slots = 2048
    const frame = g.externalBuffer('frame', 66*16)
    const objects = g.externalBuffer('objects', slots*2*80)
    const priorObjects = g.externalBuffer('priorObjects', slots*2*80)
    const vertices = g.externalBuffer('vertices', 64<<20)
    const indices = g.externalBuffer('indices', 32<<20)
    const tiles = g.externalBuffer('tiles', 64<<20)
    const coverage = g.externalBuffer('coverage', 1<<20)
    const lamps = g.externalBuffer('lamps', 1024)
    const quality = g.buffer('quality', table.length*4, table)
    const solid = g.buffer('solid', slots*20)
    const glass = g.buffer('glass', slots*20)
    const sun = g.buffer('sun', slots*20)
    const roofs = g.buffer('roofs', slots*20)
    const covers = g.buffer('covers', slots*20)
    const extra = g.buffer('extra',128)
    const lighting = g.buffer('lighting',1<<20)
    const counts = g.buffer('counts',64)
    const horizon = g.buffer('horizon', 16, Array(4).fill(0x3f800000))
    const palette = g.buffer('palette',16,Array(4).fill(0x3f800000))
    const depth = {format:'depth32-float',semantic:'depth'} as const
    const hdr = {...screen, format:'rgba16-float',semantic:'linear'} as const
    const texture = (name:string) => g.image(name,hdr)
    const prev = (name:string) => g.externalImage('prev_'+name,hdr)
    const z = g.image('depth',{...screen,...depth})
    const paneZ = g.image('paneZ',{...screen,...depth})
    const roof = g.image('roof',{...depth,width:1024,height:1024})
    const shadow = g.image('shadow',{...depth,width:1536,height:1536})
    const albedo=texture('albedo'), surfaceMap=texture('surfaceMap'), illumination=texture('illumination')
    const reprojection=texture('reprojection'), film=texture('film'), tint=texture('tint')
    const guide=texture('guide'), direct=texture('direct'), diffuse=texture('diffuse'), glossy=texture('glossy')
    const pigment=texture('pigment'), composite=texture('composite')
    const motion=g.image('motion',{...screen,format:'rg16-float',semantic:'data'})
    const deviceZ=g.image('deviceZ',{...screen,format:'r32-float',semantic:'data'})
    const history=texture('diffuseHistory'), glossHistory=texture('glossHistory'), moments=texture('moments')
    const resolve=sr ? g.image('response',{...screen,format:'r8-unorm',semantic:'data'}) : texture('stable')
    const stable=sr ? composite : resolve
    const dispatch = {indirect:g.slice(extra,32,12),limit:[65535,64,1]} as const
    g.elements('visibility',g.bind(classify,{frame,quality,objects,solid,glass,sun,roofs,covers,extra,coverage,tableOut:lighting},{}),slots)
    g.dispatch('visibleTiles',g.bind(lightTiles,{frame,coverage,lamps,palette,horizon,tableOut:lighting},{}),dispatch)
    const batch = {indices, vertices:1<<26, instances:slots*2, drawCount:slots}
    const geometry = {frame,quality,objects,vertices}
    g.draw({...batch,name:'sunlight',indirect:sun,vertex:g.bind(lightCaster,geometry,{}),
        fragment:g.bind(cutout,{tiles,frame},{}),colors:[],depth:{view:shadow}})
    g.draw({...batch,name:'shelter',indirect:roofs,vertex:g.bind(rainCaster,geometry,{}),
        fragment:g.bind(cutout,{tiles,frame},{}),colors:[],depth:{view:roof}})
    g.draw({...batch,name:'rainCover',indirect:covers,vertex:g.bind(rainCaster,geometry,{}),
        fragment:g.bind(cutout,{tiles,frame},{}),colors:[],depth:{view:roof,load:'load'}})
    g.draw({name:'mask',mask,vertex:g.bind(skyVertex,{frame,lighting,coverage},{}),
        fragment:g.bind(sky,{frame,coverage},{}),vertices:6,instances:1<<23,
        indirect:g.slice(extra,48,16),colors:[{view:albedo}],depth:{view:z,clear:0,compare:'always'}})
    const vertex=g.bind(materialVertex,{...geometry,priorObjects},{})
    g.draw({...batch,mask,cull:'back',name:'terrain',indirect:solid,vertex,
        fragment:g.bind(material,{frame,quality,tiles},{}),depth:{view:z,load:'load'},
        colors:[albedo,surfaceMap,illumination,reprojection].map(view=>({view,clear:[0,0,0,0] as const}))})
    g.draw({...batch,mask,name:'transparent',indirect:glass,vertex:g.bind(paneVertex,{frame,objects,vertices},{}),
        fragment:g.bind(transparent,{frame,tiles,opaqueZ:z},{}),depth:{view:paneZ,clear:0,compare:'greater'},
        colors:[{view:film,clear:[0,0,0,0]},{view:tint,clear:[0,0,0,0]}]})
    g.dispatch('resetStats',g.bind(clearStats,{counts},{}),[1,1,1])
    const clear=(name:string, images:View<'image'>[])=>g.draw({name,mask,vertices:3,
        vertex:g.bind(clipped,{},{}),fragment:g.bind(clearTargets,{},{}),colors:images.map(view=>({view,clear:[0,0,0,0] as const}))})
    clear('clearLight',[direct,diffuse,glossy,guide])
    clear('clearMotion',[motion,deviceZ,pigment,composite])
    clear('clearHistory',[history,glossHistory,moments,resolve])
    const grid={frame,coverage}
    const prevGuide=prev('guide'), prevDiffuse=prev('diffuseHistory'), priorMoments=prev('moments')
    const cloudGrid=g.image('cloudGrid',{width:257,height:257,format:'rgba8-unorm',semantic:'data',initial:weather()})
    const clouds={cloudGrid,gridSampler:'linear-clamp' as const}
    const lit={...grid,quality,...clouds,lamps,skyGuide:prevGuide,skyHistory:prevDiffuse,lighting,shadow,roof,albedo,surfaceMap,illumination,film,tint,reprojection,
        directOut:direct,diffuseOut:diffuse,glossyOut:glossy,guides:guide,velocity:motion,deviceZ,counts,pigment}
    if (trace) {
        const scene=g.externalAcceleration('scene')
        g.dispatch('rayQuery',g.bind(lightQuery,{...lit,scene,priorMoments,vertices,indices,tiles,objects},{}),dispatch)
    } else g.dispatch('raster',g.bind(lightRaster,lit,{}),dispatch)
    const volume=g.image('volume',{...hdr,width:640,height:360})
    g.draw({name:'clearAir',mask,vertices:3,vertex:g.bind(clipped,{},{}),
        fragment:g.bind(clearAir,{},{}),colors:[{view:volume,clear:[0,0,0,0]}]})
    const air={...dispatch,indirect:g.slice(extra,112,12)}
    g.dispatch('inscatter',g.bind(inscatter,{...grid,quality,...clouds,guide,diffuse,shadow,lamps,lighting,volume},{}),air)
    const denoise={...dispatch,indirect:g.slice(extra,64,12)}
    const warp={...grid,guide,motion,prevGuide,reprojection}
    g.dispatch('temporal',g.bind(temporal,{...warp,quality,direct,diffuse,glossy,counts,
        prevDiffuse,prevGloss:prev('glossHistory'),prevMoments:priorMoments,
        diffuseHistory:history,glossHistory,moments},{}),denoise)
    g.dispatch('spatial',g.bind(spatial,{...grid,guide,quality,direct,diffuse:history,glossy:glossHistory,
        statistics:moments,pigment,volume,composite,illumOpen:diffuse,rawGloss:glossy},{}),dispatch)
    const linearClamp='linear-clamp' as const
    g.draw({name:'precipitation',mask,vertices:6,instances:48*48*12,indirect:g.slice(extra,96,16),
        vertex:g.bind(rainVertex,{frame,roof,shadow,quality},{}),fragment:g.bind(streak,{...grid,guide,lighting,lamps},{}),
        colors:[{view:composite,load:'load',blend:'alpha'}]})
    if (sr) g.dispatch('prepareSR',g.bind(prepareSR,{...grid,current:composite,linearClamp,response:resolve},{}),dispatch)
    else g.dispatch('antialias',g.bind(antialias,{...warp,current:composite,prevStable:prev('stable'),
        linearClamp,resolved:stable},{}),dispatch)

    const quarter={...hdr,width:320,height:180}
    const seeds=g.image('highlights',quarter), glow=g.image('glow',quarter)
    g.draw({name:'clearGlow',mask,vertices:3,vertex:g.bind(clipped,{},{}),
        fragment:g.bind(clearGlow,{},{}),colors:[seeds,glow].map(view=>({view,clear:[0,0,0,0] as const}))})
    const small={...hdr,width:80,height:45}
    const glints=g.image('glints',small), halo=g.image('halo',small)
    g.draw({name:'clearHalo',mask,vertices:3,vertex:g.bind(clipped,{},{}),
        fragment:g.bind(clearGlow,{},{}),colors:[glints,halo].map(view=>({view,clear:[0,0,0,0] as const}))})
    const bloom={...dispatch,indirect:g.slice(extra,80,12)}
    g.dispatch('highlights',g.bind(highlights,{...grid,source:stable,destination:seeds,distant:glints},{}),bloom)
    g.dispatch('bloom',g.bind(radial,{...grid,source:seeds,destination:glow,linearClamp},{}),bloom)
    g.dispatch('halo',g.bind(diffuseGlow,{...grid,source:glints,destination:halo,linearClamp},{}),bloom)
    const source=sr ? reconstruct(g,layers,stable,deviceZ,motion,resolve,fg) : stable
    const outputSize=sr ? {width:1920,height:1080,layers} : screen
    const display=g.image('display',{...outputSize,format:'rgba8-unorm',semantic:'display'})
    const scene=fg ? g.image('sceneColor',{...outputSize,format:'rgba8-unorm',semantic:'display'}) : display
    const panel=fg ? g.image('withUi',{...outputSize,format:'rgba8-unorm',semantic:'display'}) : display
    const handDepth=g.image('handDepth',{...outputSize,...depth})
    g.draw({name:'present',mask,vertices:3,vertex:g.bind(full,{},{}),colors:[{view:scene}],
        fragment:g.bind(present,{...grid,quality,source,guide,direct,glossy,motion,
            stats:moments,albedo,raw:diffuse,pigment,glow,halo,linearClamp},{})})
    const hand=g.externalBuffer('hand',1<<20), ui=g.externalBuffer('ui',4<<20), atlas=g.externalBuffer('atlas',8<<20)
    if (fg) g.copy('beforeUi',scene,panel)
    const colors=[{view:panel,load:'load',blend:'alpha'}] as const
    g.draw({mask,name:'hand',vertex:g.bind(palm,{frame,hand},{}),
        fragment:g.bind(handColor,{atlas,coverage,frame},{}),vertices:1<<22,
        colors,depth:{view:handDepth},indirect:g.slice(extra,0,16)})
    g.draw({mask,name:'interface',vertex:g.bind(widget,{frame,ui},{}),
        fragment:g.bind(paint,{atlas,coverage,frame},{}),vertices:1<<24,colors,indirect:g.slice(extra,16,16)})
    if (fg) {
        interpolate(g,scene,panel,deviceZ,motion,sr)
        g.draw({name:'capture',vertices:3,vertex:g.bind(captureOnly,{frame},{}),colors:[{view:display}],
            fragment:g.bind(mirror,{source:panel},{})})
    }
    const output=(view:View)=>({view})
    return g.plan({display:output(display),guide:output(guide),diffuseHistory:output(history),
        glossHistory:output(glossHistory),moments:output(moments),...(sr ? {} : {stable:output(stable)}),
        stats:{view:g.slice(lighting,0,16),readback:true},rays:{view:counts,readback:true}},
        {timing:true,labels:true,graph:true,resources:true})
}
