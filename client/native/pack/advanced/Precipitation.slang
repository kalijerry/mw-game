#include "Frame.slangh"
#define MW_ADVANCED
#include "../World.slang"
#include "Atmosphere.slangh"

// 阴影和落雨方向的遮挡表共用镂空纹理与树叶摆动。
SunPixel canopy(uint id,uint instance,bool rain) {
    Pixel f=terrain(id,instance,0);
    if ((f.info.y&3u)==1u) f.pos+=movingLeaves(f.pos,f.light.y,frame[6].x);
    SunPixel s;
    s.clip=float4(rain ? rainPosition(f.pos) : keyPosition(f.pos),1.);
    s.uv=f.uv;
    // 透明层的材料仍然可以挡雨。玻璃与水使用完整网格，植物继续按叶片镂空裁剪。
    s.tile=rain && instance>=uint(frame[7].x) ? 0x80000000u : f.info.x;
    return s;
}
[shader("vertex")]
SunPixel lightCaster(uint id:SV_VulkanVertexID,uint instance:SV_VulkanInstanceID) {
    return canopy(id,instance,false);
}
[shader("vertex")]
SunPixel rainCaster(uint id:SV_VulkanVertexID,uint instance:SV_VulkanInstanceID) {
    return canopy(id,instance,true);
}

[[vk::binding(16)]] Texture2D<float> roof;
[[vk::binding(17)]] Texture2DArray<float4> guide;
struct Particle {
    float4 clip:SV_Position;
    float3 uvz:TEXCOORD0;
    nointerpolation float3 light:TEXCOORD1;
    nointerpolation uint eye:TEXCOORD2;
    nointerpolation float3 center:TEXCOORD3;
    nointerpolation float3 radiance:TEXCOORD4;
};
#include "Drops.slangh"
float2 particleUV(uint i) {
    return float2(i==1 || i==4 || i==5 ? 1. : -1.,i==2 || i==3 || i==5 ? 1. : -1.);
}
// 固定格内的散射微粒。中心、尺寸、光照及漂移两眼一致，片元阶段按本眼可见深度裁剪。
Particle mote(uint id,uint instance,uint eye) {
    Particle o=(Particle)0;
    o.clip=float4(2.,2.,2.,1.);
    o.eye=eye;
    float3 head=stable(0.);
    int3 offset=int3(instance%12,instance/144,(instance/12)%12)-6;
    int3 cell=int3(floor(head))+offset;
    uint3 bits=asuint(cell)*uint3(117089,842897,717419);
    uint key=bits.x^bits.y^bits.z;
    float seed=randomCell(key);
    bool water=submerged();
    if (seed>(water ? .51 : .29)) return o;
    float t=frame[6].x*(water ? .47 : .75);
    float3 p=float3(cell)-head+float3(randomCell(key+1),randomCell(key+2),randomCell(key+3));
    p+=float3(.197,.126,.091)*sin(float3(.74,1.16,.93)*t+seed*float3(361.,277.,102.));
    float distance=length(p);
    if (distance<.34 || distance>5.5 || (water && p.y>waterDepth())) return o;
    float fade=smoothstep(.34,1.24,distance)*(1.-smoothstep(2.8,5.5,distance));
    float3 l=keyDirection();
    float mu=saturate(dot(p,l)/distance);
    float power=sunMap(shadow,p,.00032)*(.27+.73*mu*mu);
    float phase=seed*267.+t*2.6;
    float intensity=fade*(.68+.32*sin(phase))*detailStyle().y;
    if (water) intensity*=frame[52].y*(.15+.42*power)*daylight()+frame[52].z*.14;
    else intensity*=dawnMist()*airStyle().w*power*saturate(luma(sunlight()))*.92;
    if (intensity<.018) return o;
    float2 uv=particleUV(id);
    float size=(water ? .002 : .0014)+.002*randomCell(key+5);
    float width=max(size,distance*1.11/frame[8].w);
    p+=width*(frame[0].xyz*uv.x+frame[1].xyz*uv.y);
    o.clip=project(p,eye);
    o.clip.xy-=2.*jitter()/frame[8].zw*o.clip.w;
    o.uvz=float3(uv,o.clip.w);
    o.light=float3(intensity*size/width,seed,water ? -1. : -2.);
    return o;
}

// 雨滴只重定向环境光。大部分能量来自宽阔的天穹，主光只在顺光一侧留下短促的反光。
float3 rainLight(float3 p,float distance,float size) {
    float day=daylight();
    float3 dome=lerp(float3(.009,.016,.037),float3(.29,.345,.414),day);
    float3 sky=lerp(dome,linearize(frame[4].rgb),.24);
    sky*=1.-.31*storm();
    float angle=saturate(dot(p/distance,keyDirection()));
    float forward=angle*angle;
    forward*=forward;
    float visible=frame[11].x>0. ? sunMap(shadow,p,.00034) : 1.;
    float3 beam=keyLight()*visible*(.028+.37*forward*forward);
    return (.55+.42*size)*(sky+beam);
}
float3 rainLamps(float3 p,uint2 pixel,uint eye) {
    uint bits=lighting[4+tileAt(pixel,eye)*5];
    float3 energy=0.;
    while (bits!=0) {
        uint i=firstbitlow(bits);
        bits&=bits-1;
        float4 light=lamps[2*i];
        float falloff=saturate(1.-length(p-light.xyz)/min(4.5,light.w));
        energy+=lamps[2*i+1].rgb*(falloff*falloff);
    }
    return energy*.21;
}

// 格心沿固定斜线下落，两眼共享粒子编号、寿命、溅起时刻与世界位置。
// 仅改变观察基和投影，避免把近景雨幕贴在屏幕上。
[shader("vertex")]
Particle rainVertex(uint id:SV_VulkanVertexID,uint instance:SV_VulkanInstanceID,uint eye:SV_ViewID) {
    Particle o=(Particle)0;
    o.clip=float4(2.,2.,2.,1.);
    o.eye=eye;
    if (suspended()) return mote(id,instance,eye);
    uint w=rainWidth(), h=rainCount()/(w*w);
    int3 offset=int3(instance%w,instance/(w*w),(instance/w)%w)-int3(w/2,h/2,w/2);
    float3 head=stable(0.);
    float3 axis=fallAxis();
    float3 scale=dropScale();
    float3 grid=rainGrid(head);
    int3 cell=int3(floor(grid/scale))+offset;
    uint key=dropKey(cell);
    float power=randomCell(key+1);
    if (power>frame[15].w*waterStyle().w) return o;
    float3 position=(float3(cell)+dropOffset(key))*scale-grid;
    position.xz-=position.y*rainSlope();
    float distance=length(position);
    float fade=smoothstep(.52,1.35,distance)*(1.-smoothstep(w*.29,w*.46,distance))*
        (1.-smoothstep(6.,8.6,abs(position.y)));
    float floorY=rainCeiling(roof,position);
    if (fade<=0. || position.y<floorY-.51) return o;
    // 地面处把同一段短线收缩为短促的溅落。
    float age=saturate((floorY-position.y)*2.);
    bool splash=position.y<floorY;
    float2 uv=particleUV(id);
    // 粒径与降雨密度分离。用像素足迹柔化远处的细线，眼前散焦的水滴只扩宽轮廓。
    float size=randomCell(key+5);
    float width=.0028+.0024*size;
    float footprint=max(width,distance*1.05/frame[8].w)+.003*(1.-smoothstep(.65,2.1,distance));
    float alpha=(.225+.241*size)*fade*width/footprint;
    o.center=position;
    o.radiance=rainLight(position,distance,size);
    float3 side=cross(axis,position);
    side*=rsqrt(max(.00001,dot(side,side)));
    if (splash) {
        float angle=power*271.;
        position.xz-=(floorY-position.y)*rainSlope();
        position.xz+=float2(cos(angle),sin(angle))*age*.099;
        position.y=floorY+.013+age*(1.-age)*.32;
        position+=(.009+.005*size)*(side*uv.x+float3(0,uv.y,0));
        alpha*=1.23*(1.-age);
    } else {
        float dy=min((.056+.078*size)*(1.+.24*storm()),max(.001,position.y-floorY));
        position+=axis*dy*uv.y+side*footprint*uv.x;
    }
    o.clip=project(position,eye);
    o.clip.xy-=2.*jitter()/frame[8].zw*o.clip.w;
    o.uvz=float3(uv,o.clip.w);
    o.light=float3(alpha,size,splash ? 1. : 0.);
    return o;
}
[shader("fragment")]
float4 streak(Particle i):SV_Target {
    uint2 pixel=uint2(i.clip.xy);
    if (!covered(pixel,i.eye)) discard;
    float z=guide.Load(int4(pixel,i.eye,0)).z;
    if (z>0. && i.uvz.z>=z) discard;
    float2 uv=i.uvz.xy;
    if (frame[48].w==22.) {
        float3 tint=i.uvz.z<3. ? float3(1.,.09,.02) : i.uvz.z<7. ? float3(.1,1.,.21) : float3(.11,.32,1.);
        if (i.light.z>0.) tint=1.;
        return float4(tint,saturate(3.*i.light.x*(1.-.53*dot(uv,uv))));
    }
    if (i.light.z<0.) {
        float3 glow=i.light.z==-1. ? float3(.49,.93,1.21) : float3(2.73,1.49,.48);
        return float4(glow,saturate(i.light.x*exp2(-4.7*dot(uv,uv))));
    }
    // 亮部的雨丝也能变暗。保留透过水滴的背景，只有微小的落水高光接近白色。
    bool splash=i.light.z>0.;
    float tail=smoothstep(-1.,-.30,uv.y)*(1.-smoothstep(.51,1.,uv.y));
    float shape=splash ? exp2(-4.6*dot(uv,uv)) : exp2(-2.98*uv.x*uv.x)*tail;
    float3 c=i.radiance+rainLamps(i.center,pixel,i.eye);
    float glint=exp2(-24.*dot(uv-float2(.12,.42),uv-float2(.12,.42)));
    return float4(c*(1.+(splash ? .63 : .29)*glint),i.light.x*shape);
}
