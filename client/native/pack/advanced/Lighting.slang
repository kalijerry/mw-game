#include "Frame.slangh"
#define MW_ADVANCED
#include "../World.slang"
#include "Atmosphere.slangh"
#include "Clouds.slangh"
#include "SkyLight.slangh"
#ifdef MW_RASTER_ONLY
bool blocked(float3 p,float3 d,float distance) { return false; }
float4 traceSurface(float3 p,float3 d,float distance,float openness,bool bottom,out float sun) {
    sun=0.;
    return float4(0.);
}
float4 traceColor(float3 p,float3 d,float distance,float openness) { return float4(0.); }
#else
#include "Query.slangh"
#endif

[[vk::binding(36)]] Texture2D<float> roof;
[[vk::binding(19)]] Texture2DArray<float4> albedo;
[[vk::binding(20)]] Texture2DArray<float4> surfaceMap;
[[vk::binding(21)]] Texture2DArray<float4> illumination;
[[vk::binding(22)]] Texture2DArray<float4> film;
[[vk::binding(23)]] Texture2DArray<float4> tint;
[[vk::binding(24)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> directOut;
[[vk::binding(25)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> diffuseOut;
[[vk::binding(26)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> glossyOut;
[[vk::binding(27)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> guides;
[[vk::binding(28)]] Texture2DArray<float4> reprojection;
[[vk::binding(29)]] [[vk::image_format("rg16f")]] RWTexture2DArray<float2> velocity;
[[vk::binding(30)]] [[vk::image_format("r32f")]] RWTexture2DArray<float> deviceZ;
[[vk::binding(31)]] RWStructuredBuffer<uint> counts;
[[vk::binding(33)]] Texture2DArray<float4> skyGuide;
[[vk::binding(34)]] Texture2DArray<float4> skyHistory;
[[vk::binding(32)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> pigment;
[shader("compute")]
[numthreads(16,1,1)]
void clearStats(uint i:SV_GroupIndex) { counts[i]=0; }

float3 scatter(float2 u, float3 axis, float radius) {
    float3 b = abs(axis.y)<.95 ? float3(0,1,0) : float3(1,0,0);
    float3 t = normalize(cross(b,axis));
    float a = 6.2831853*u.x;
    return normalize(axis+radius*sqrt(u.y)*(t*cos(a)+cross(axis,t)*sin(a)));
}
#include "Indirect.slangh"
#include "Water.slangh"
#include "Drops.slangh"
#include "Surface.slangh"
#include "Optics.slangh"
#include "Weather.slangh"
void shadePixel(uint3 at, bool query) {
    int4 addr = int4(at,0);
    float2 pixel = float2(at.xy)+.5+jitter();
    float3 dir = worldRay(pixel,at.z);
    float4 data=illumination.Load(addr), layer=film.Load(addr);
    float4 coat=tint.Load(addr);
    surfaceAbove(dir,at.z,data.w,layer,coat);
    if (layer.w<=0. && data.w>9. && dir.y<0.) sealWater(at,data.w,layer,coat);
    bool pane = layer.w>0., waterFace = layer.z<0.;
    float z = pane ? layer.w : data.w;
    // 两个维度分别旋转，避免软阴影与漫反射的方位、半径沿同一条线重复。
    float seed = frac(hash21(float2(at.xy)) + frame[48].y*.75487766);
    float2 rnd = float2(seed,frac(hash21(float2(at.yx)+47.21)+frame[48].y*.56984029));
    if (frame[14].x>0.) InterlockedAdd(counts[at.z*8],1);
    if (z<=0.) {
        float2 skyPixel = frame[51].w<0. ? pixel : pixel-jitter();
        dir = worldRay(skyPixel,at.z);
        float3 old = oldPixel(dir,at.z,true);
        velocity[at] = old.xy-skyPixel;
        deviceZ[at] = 1.;
        // 通过运动矢量确定同眼天空。缓慢移动时隔帧刷新交错的云，显露边缘即时采样。
        float2 prior=old.xy-(frame[51].w<0. ? frame[51].xy : float2(0.));
        int4 previous=int4(int2(floor(prior)),at.z,0);
        bool checker=((at.x+at.y+uint(frame[48].y))&1u)!=0;
        bool cached=frame[48].z>0. && checker && rays().w>=6. && abs(frame[51].w)==1. &&
            all(previous.xy==int2(at.xy)) && length(old.xy-skyPixel)<.67 && abs(frame[6].x-frame[30].x)<.08 &&
            validPixel(previous.xy,at.z) && skyGuide.Load(previous).w==-1.;
        float4 cloud;
        if (cached) cloud=skyHistory.Load(previous);
        else cloud=clouds(dir,seed,at.z);
        directOut[at]=float4(heavens(dir),cloud.a);
        pigment[at]=0.; guides[at] = float4(0,0,0,-1.);
        diffuseOut[at] = cloud; glossyOut[at] = 0.;
        return;
    }
    float distance = z / max(.0001,dot(dir,frame[18+at.z*4].xyz));
    float3 pos = eyeOffset(at.z)+dir*distance;
    float3 fixedPos = stable(pos);
    float4 a = albedo.Load(addr), m = surfaceMap.Load(addr), repro = reprojection.Load(addr);
    float3 n = decodeN(pane ? layer.xy : m.xy);
    if (dot(n,dir)>0.) n=-n;
    if (waterFace) n=waves(fixedPos,pos,n,distance);
    float rough = pane ? (waterFace ? .116 : .215) : m.z;
    bool thin=!pane && m.w==-1.;
    float metal = pane ? 0. : max(0.,m.w);
    float openSky = saturate(pane ? coat.w : data.y);
    float3 base = a.rgb;
    float pool=0.;
    if (!pane && data.z<.01 && metal<.7)
        pool=puddleFilm(pos,fixedPos,openSky,thin,saturate(-m.w-2.),base,n,rough);
    float3 f0 = lerp(.037,base,metal);
    if (pane) {
        f0=waterFace ? float3(.02037) : float3(.045);
        base=coat.rgb;
        a.a=1.;
        data.z=0.;
    }
    float3 l = keyDirection();
    float nl=saturate(dot(n,l));
    float transmission=thin ? .27+.56*pow(saturate(dot(dir,l)),4.) : 0.;
    nl=thin ? .67*nl+transmission*(1.-nl*.53) : nl;
    float3 origin=pos+(thin ? l : n)*.024;
    float vis = 1.;
    float4 budget = rays();
    uint total=0, hits=0, diffuse=0, glints=0;
    if (nl>.001 && l.y>.001 && openSky>.003) {
        if (query && budget.x>=1. && distance<max(48.,budget.y*1.4)) {
            uint samples=distance>42. ? 1 : min(distance>23. ? 2u : 4u,uint(budget.x));
            for (uint i=0;i<samples;i++) {
                float3 sunRay=scatter(frac(rnd+i*float2(.382,.721)),l,.016);
                bool shadowed=blocked(origin,sunRay,max(40.,budget.y));
                hits+=shadowed?1:0;
                total++;
            }
            vis=1.-float(hits)/samples;
        } else {
            float3 jittered=origin+((rnd.x-.5)*frame[9].xyz+(rnd.y-.5)*frame[10].xyz)*.12;
            vis=sunMap(shadow,jittered,.00056);
        }
        vis*=cloudCover(fixedPos);
    }
    float3 diffuseColor = base*(1.-metal);
    float3 highlight=specular(n,l,-dir,f0,rough);
    float3 direct=(diffuseColor*nl+highlight*(thin ? .094 : 1.))*keyLight()*openSky;
    float3 localSpecular=0.;
    if (waterFace) {
        direct=highlight*keyLight()*openSky;
        if (submerged()) direct=0.;
    } else if (submerged()) {
        float depth=max(0.,waterDepth()-pos.y);
        direct*=exp(-depth*float3(.23,.062,.044))*(1.+1.82*caustics(fixedPos,depth));
    }
    uint bits = lighting[4+tileAt(at.xy,at.z)*5];
    float block = max(data.x,saturate(1.-distance/9.)*frame[12].w*lightStyle().w);
    float3 warm = float3(1.21,.66,.31)*block*block;
    bool bounce=query && lightingStyle().x>0. && distance<budget.z*3. && metal<.95 && !pane;
    bool reuse=bounce && !thin && reuseBounce(at,repro,n,z,block,bits);
    if (!pane && !reuse) a.a*=contact(at,z,dir*distance,n,seed);
    uint local=0;
    while (bits!=0) {
        uint i=firstbitlow(bits);
        bits &= bits-1;
        float4 light=lamps[i*2];
        float3 delta=light.xyz-origin;
        float d=length(delta);
        if (d>=light.w || d<.02) continue;
        float3 wi=delta/d;
        float facing=saturate(dot(n,wi));
        if (facing<=0.) continue;
        if (query && local<uint(budget.x) && d>.87 && distance<48.) {
            local++;
            if (blocked(origin,wi,d-.79)) { hits++; continue; }
        }
        float power = saturate(1.-d/light.w);
        float3 point=lamps[i*2+1].rgb*power*power*lampGain(stable(light.xyz));
        warm+=point*2.48*facing;
        localSpecular+=point*specular(n,wi,-dir,f0,max(.21,rough))*.76;
    }
    float3 ambient=float3(.009,.011,.017)+openSky*lerp(float3(.036,.062,.14),float3(.277,.369,.574),daylight())*
        (.74+.26*n.y)*(1.-.42*frame[6].z);
    ambient+=openSky*float3(.056,.022,.039)*twilight();
    ambient*=lightStyle().x;
    float3 indirect=0.;
    if (bounce && !reuse)
        indirect=ambientBounce(pos,n,rnd,budget.z,openSky,distance,ambient,diffuse,hits);
    float3 reflected=reflect(dir,n);
    float skyVis=openSky*lerp(.16,1.,smoothstep(-.62,.19,reflected.y));
    float4 gloss=float4(0.);
    bool reflectLight=lightingStyle().y>0.;
    if (query && reflectLight && !thin && distance<budget.y && (rough<.56 || metal>.4)) {
        float blur=waterFace || pool>.92 ? .19 : .75;
        float3 ray=scatter(frac(rnd+.35),reflected,rough*rough*blur);
        if (dot(ray,n)>0.) {
            gloss=traceColor(origin,ray,budget.y,openSky);
            glints++; hits+=gloss.w>0.?1:0;
        }
    }
    else if (reflectLight && (waterFace || rough<.22))
        gloss=screenHit(at.z,origin,reflected,26.);
    if (reflectLight && waterFace && submerged()) {
        float path=gloss.w>0. ? gloss.w : 32.;
        gloss.rgb=waterPath(gloss.rgb,path,frame[52].y,frame[52].z);
    } else if (reflectLight && gloss.w==0.) {
        if (waterFace || rough<.26) gloss.rgb=mirrorSky(reflected,fixedPos,distance)*openSky;
        else gloss.rgb=skyLight(reflected)*skyVis;
    }
    if (!submerged() && gloss.w>0.) {
        float farFog=smoothstep(frame[4].w,max(frame[4].w+1.,frame[5].w),gloss.w+distance);
        float optical=gloss.w*(.00153+.003*frame[6].y+.0021*dawnMist());
        gloss.rgb=lerp(gloss.rgb,skyLight(reflected)*openSky,1.-(1.-farFog)*exp(-optical));
    }
    float3 f=f0+(max(f0,1.-rough)-f0)*pow(1.-saturate(dot(n,-dir)),5.);
    f*=thin ? .047 : (1.-.64*rough)*(1.-.53*rough);
    if (!pane && metal<.1 && pool<.1)
        f*=lerp(1.,.28,smoothstep(.47,.95,rough));
    if (metal>.4) f=lerp(f,f0,metal*.78);
    if (pool>0.) {
        float3 layerF=lerp(.032,1.,pow(1.-saturate(dot(n,-dir)),4.));
        f=lerp(f,lerp(layerF,1.,.12),pool);
        diffuseColor*=1.-pool*f;
    }
    float path=0.;
    if (waterFace) {
        InterfaceLight t=waterInterface(at.z,pos,dir,n,openSky,distance,query,glints,hits);
        path=t.path;
        f=submerged() ? t.reflectance : lerp(t.reflectance,1.,.132);
        diffuseColor=t.color*(1.-f);
        ambient=warm=0.;
        data.z=1.;
    } else if (pane && layer.z<.995) {
        float alpha=saturate(layer.z);
        float3 background=paneBackground(at.z,pos,n,dir,distance,alpha,openSky,query,glints,hits);
        float3 transmission=lerp(1.,max(.016,base),.52*alpha);
        float3 surface=base*(ambient+warm+keyLight()*nl*vis*openSky);
        diffuseColor=lerp(background*transmission,surface,alpha)*(1.-f);
        direct=highlight*keyLight()*openSky;
        ambient=warm=0.;
        data.z=1.;
    }
    gloss.rgb*=f*(waterFace ? .988 : 1.-.32*rough);
    if (frame[14].x>0.) {
        uint offset=at.z*8;
        InterlockedAdd(counts[offset+1],total);
        InterlockedAdd(counts[offset+2],local);
        InterlockedAdd(counts[offset+3],diffuse);
        InterlockedAdd(counts[offset+4],glints);
        InterlockedAdd(counts[offset+5],hits);
    }
    float3 old = oldPixel(pos-shift(0)+shift(24),at.z,false);
    velocity[at] = pane ? old.xy-pixel : repro.xy;
    deviceZ[at] = saturate((z-.035)*frame[2].w/((frame[2].w-.035)*z));
    guides[at] = float4(encodeN(n),z,pane ? (waterFace ? -2. : -3.) : repro.w);
    directOut[at]=float4(direct,vis);
    gloss.rgb=(gloss.rgb+localSpecular)*lightingStyle().y;
    if (!pane) data.z*=lightingStyle().z;
    float skyMark=pool>.16 && frame[15].w>.01 ? -max(.001,openSky) : openSky;
    float3 soft=reuse ? skyHistory.Load(addr).rgb : (ambient+warm+indirect)*a.a;
    diffuseOut[at]=float4(soft,skyMark);
    glossyOut[at]=gloss;
    // 透射基色单独输出，时域滤波不直接模糊材质。
    pigment[at]=float4(diffuseColor+metal*base*.06,data.z);
    if (frame[48].w==14.) pigment[at]=float4(pool,waterFace ? 1. : 0.,frame[6].y*.25,0.);
    if (frame[48].w==15.) pigment[at]=float4(gloss.rgb,0.);
    if (frame[48].w==16.) pigment[at]=float4(indirect*2.,0.);
    if (frame[48].w==17.) pigment[at]=float4(waterFace ? sqrt(saturate(diffuseColor)) : float3(0.),0.);
    if (frame[48].w==18.) pigment[at]=waterFace ? float4(log2(1.+path)/5.,f.r,path>31. ? 1. : 0.,0.) : float4(0.);
    if (frame[48].w==19.) pigment[at]=float4(rough,metal,saturate(data.z/4.),0.);
    if (frame[48].w==11.) pigment[at]=float4(.25*total,local+.4*diffuse,glints,0.);
}
void shadeTile(uint3 group,uint3 lane,bool query) {
    uint3 at;
    bool visible=locate(group,lane,at);
    if (at.z<2 && all(lane.xy==0) && frame[14].x>0.) InterlockedAdd(counts[at.z*8+7],1);
    if (visible) shadePixel(at,query);
}
[shader("compute")]
[numthreads(16,16,1)]
void lightRaster(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    shadeTile(group,lane,false);
}
[shader("compute")]
[numthreads(16,16,1)]
void lightQuery(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    shadeTile(group,lane,true);
}
