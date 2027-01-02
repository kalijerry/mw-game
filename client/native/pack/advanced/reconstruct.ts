import type {Renderer, View, PassPackage} from 'studio/renderer'
type Image = View<'image'>
const common = {
    contract:1, configVersion:1,
    views:{mode:'single',maxBatch:1,history:true}
} as const
const sample=(view:Image)=>({view,access:'sample' as const})

export function reconstruct(g:Renderer,layers:1|2,color:Image,depth:Image,motion:Image,response:Image,fg:boolean) {
    const manifest=fg ? 'reconstruction/pass.json' : 'reconstruction/sr.json'
    const sr:PassPackage={...common,manifest,name:'upscale'}
    const result=g.image('upscaled',{width:1920,height:1080,layers,format:'rgba16-float',semantic:'linear'})
    for (let eye=0;eye<layers;eye++) {
        const at=(image:Image)=>g.slice(image,eye,1)
        g.external({name:'upscale'+eye,extension:sr,config:[67],budgetBytes:512<<20,
            bindings:[{id:'eye'+eye,ports:{color:sample(at(color)),depth:sample(at(depth)),
                motion:sample(at(motion)),response:sample(at(response)),result:{view:at(result),access:'write'}}}]})
    }
    return result
}

// 仅最后一步交接。颜色、无界面场景、深度和运动在一组共享分配中一起转移所有权。
export function interpolate(g:Renderer,scene:Image,withUi:Image,depth:Image,motion:Image,sr:boolean) {
    const manifest=sr ? 'reconstruction/pass.json' : 'reconstruction/fg.json'
    const fg:PassPackage={...common,manifest,name:'frameGenerate',execution:'external'}
    g.external({name:'frameGenerate',extension:fg,budgetBytes:1024<<20,config:[0,0,0],
        bindings:[{id:'eye0',ports:{scene:sample(scene),depth:sample(depth),motion:sample(motion),
            color:{view:withUi,access:'update'}}}]})
}
