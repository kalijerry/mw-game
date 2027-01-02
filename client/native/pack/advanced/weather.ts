// 稳定的周期场只在离线构图时生成。底图不含天气、时钟、相机或任何眼睛专属的状态。
function cell(x:number, y:number) {
    let h=(Math.imul(x,0x2c1b3c6d)+Math.imul(y,0x297a2d39)+0x47ac317b)>>>0
    h=Math.imul(h^(h>>>16),0x21f0aaad)
    h=Math.imul(h^(h>>>15),0x735a2d97)
    return ((h^(h>>>15))>>>8)/16777216
}
function ease(f:number) { return f*f*f*(f*(f*6-15)+10) }
function lerp(a:number,b:number,t:number) { return a+(b-a)*t }
function tile(u:number,v:number,n:number) {
    const x=u*n, y=v*n
    const i=Math.floor(x), j=Math.floor(y), mask=n-1
    const a=cell(i&mask,j&mask), b=cell((i+1)&mask,j&mask)
    const c=cell(i&mask,(j+1)&mask), d=cell((i+1)&mask,(j+1)&mask)
    const f=ease(x-i)
    return lerp(lerp(a,b,f),lerp(c,d,f),ease(y-j))
}

export function weather() {
    const size=257, bytes=new Uint8Array(size*size*4)
    // 额外的末行末列与首行首列相同，钳位采样在周期边界仍能双线性插值。
    for (let j=0;j<size;j++) for (let i=0;i<size;i++) {
        const x=i&255, y=j&255, u=x/256, v=y/256
        const a=u+.031*(tile(u+.473,v+.473,8)-.5)
        const b=v+.031*(tile(u-.218,v-.218,8)-.5)
        const shape=.58*tile(a,b,16)+.247*tile(a+.43,b+.43,32)+.119*tile(a+.13,b+.13,64)+.054*tile(a,b,128)
        const high=.66*tile(u-.154,v-.154,32)+.34*tile(u-.34,v-.34,64)
        const p=(j*size+i)*4
        // 前两通道为相邻的三维噪声切片，后两通道为积云及薄云底图。
        bytes[p]=Math.round(255*cell(x,y))
        bytes[p+1]=Math.round(255*cell((x+43)&255,(y+71)&255))
        bytes[p+2]=Math.round(255*shape)
        bytes[p+3]=Math.round(255*high)
    }
    return bytes
}
