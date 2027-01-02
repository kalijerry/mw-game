#include "Frame.slangh"
#include "Atmosphere.slangh"
#include "Clouds.slangh"
[[vk::binding(1)]] Texture2DArray<float4> guide;
[[vk::binding(2)]] Texture2DArray<float4> diffuse;
[[vk::binding(3)]] Texture2D<float> shadow;
[[vk::binding(4)]] StructuredBuffer<float4> lamps;
[[vk::binding(5)]] StructuredBuffer<uint> lighting;
[[vk::binding(6)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> volume;

[shader("fragment")]
float4 clearAir():SV_Target { return float4(0.); }

float3 lampHaze(float3 camera,float3 dir,float distance,uint mask,float density) {
    float3 light=0.;
    while (mask!=0) {
        uint index=firstbitlow(mask);
        mask&=mask-1;
        float4 source=lamps[index*2];
        float3 d=source.xyz-camera;
        float extent=min(6.,source.w*.74);
        float center=dot(d,dir);
        if (center < -extent || center>distance+extent) continue;
        float radius=length(center*dir-d);
        if (radius>=extent) continue;
        float r=sqrt(max(0.,extent*extent-radius*radius));
        float path=max(0.,min(center+r,distance)-max(center-r,0.));
        float energy=exp2(-5.*radius/extent)*path*density;
        light+=lamps[index*2+1].rgb*energy*lampGain(stable(source.xyz));
    }
    return light;
}
// 视线穿过的近处湿空气。远景雾按视距单独收敛，不能把树缝后的天空排除在外。
float4 integrate(uint3 at,float seed) {
    int4 addr=int4(at,0);
    float3 dir=worldRay(float2(at.xy)+.5+jitter(),at.z);
    float3 camera=eyeOffset(at.z);
    float z=guide.Load(addr).z;
    float distance=z<=0. ? 56. : min(56.,z/max(.001,dot(dir,frame[18+4*at.z].xyz)));
    float openness=z<=0. ? 1. : saturate(abs(diffuse.Load(addr).a));
    float3 eye=stable(camera), sun=keyDirection();
    float low=dawnMist(), day=daylight();
    float wet=frame[6].y, cloud=frame[6].z;
    bool water=submerged();
    float3 lightingDir=water ? -refract(-sun,float3(0,1,0),.75019) : sun;
    float mu=dot(lightingDir,dir);
    float phase=.61/pow(max(.134,1.397-1.26*mu),1.5);
    float mist=.00116+.00188*wet+.0047*cloud+.00438*low+.0016*dust();
    float3 scattering=lerp(float3(.012,.022,.065),float3(.36,.47,.65),day);
    scattering+=float3(.21,.075,.042)*low;
    scattering*=(.041+.73*openness)*(1.-low*.47);
    float3 tint=lerp(float3(1.),float3(1.12,.84,.59),low);
    float3 sunlightFog=airStyle().w*keyLight()*tint*(.044+(.064+.19*low)*phase);
    if (lunarLight()) sunlightFog*=mistStyle().w;
    if (water) {
        mist=.067*fluidStyle().y;
        sunlightFog*=float3(.14,.63,.79)*frame[52].y;
        scattering=0.;
    }
    if (!water) {
        float cave=(1.-smoothstep(48.,70.,eye.y))*(1.-openness);
        mist*=lerp(1.,1.29*mistStyle().y,cave);
        scattering=lerp(scattering,float3(.032,.044,.061)*(.6+.4*day),cave);
    }
    mist*=airStyle().z;
    float3 color=0.;
    float trans=1.;
    uint n=uint(filterSettings().x)*3;
    if (n==0) return float4(0.,0.,0.,1.);
    bool sunlit=sun.y>.035 && frame[11].x>0.;
    if (!sunlit) n=min(n,5u);
    // 体积只沿视线取两处云影，近处和远处分别衰减。与表面光照共用云底投影。
    float shadeA=1., shadeB=1.;
    if (sunlit && airStyle().w>0.) {
        shadeA=cloudCover(eye+dir*distance*.19);
        shadeB=distance>9. ? cloudCover(eye+dir*distance*.75) : shadeA;
    }
    if (distance<7.) n=min(n,9u);
    float2 drift=frame[6].x*float2(.017,.006);
    float2 horizontal=eye.xz*.039+drift;
    float nearNoise=noise2(horizontal), farNoise=noise2(horizontal+dir.xz*distance*.039);
    float clumps=nearNoise;
    float beam=0., blocked=0., samples=0., filtered=0.;
    bool canopy=sunlit && low>.02 && !water && frame[48].x>=3.;
    float2 arm=float2(.807,.59);
    for (uint i=0;i<n;i++) {
        float a=float(i)/n, b=float(i+1)/n;
        float start=lerp(a,a*a,.48), end=lerp(b,b*b,.48);
        float sample=lerp(start,end,seed);
        float t=distance*sample;
        float3 p=camera+dir*t;
        float height=eye.y+dir.y*t;
        if ((i&3u)==0 && !water && frame[48].x>=3.)
            clumps=noise2(horizontal*2.8+dir.xz*t*.109+float2(.083,-.075)*height);
        float field=.48+.69*lerp(nearNoise,farNoise,sample)+.36*clumps;
        float density=water ? mist : mist*field*exp2(clamp((65.-height)*.031,-3.8,1.));
        float visibility=sunlit ? sunMap(shadow,p,.00031) : 0.;
        if (water) {
            float depth=max(0.,waterDepth()-p.y);
            float2 uv=eye.xz+dir.xz*t+lightingDir.xz*depth/max(.12,lightingDir.y);
            visibility*=exp(-.21*depth)*(.47+1.5*pow(noise2(uv*1.31+drift*6.),3.));
        }
        float lost=1.-exp(-density*((end-start)*distance));
        float lit=trans*lost*visibility*lerp(shadeA,shadeB,smoothstep(.19,.75,sample));
        // 用光源正交平面上的邻近射线识别树冠和屋檐。只让实际穿过缝隙的光变亮。
        if (canopy && (i&1u)==0) {
            float3 across=(frame[9].xyz*arm.x+frame[10].xyz*arm.y)*(.81+min(2.2,t*.085));
            float edges=sunMap(shadow,p+across,.00034)+sunMap(shadow,p-across,.00034);
            float shade=1.-.5*edges;
            blocked+=shade;
            // 中间通光、两边被叶片挡住的窄光束。此处只复用已读的深度，不再查阴影图。
            filtered+=lit*shade*shade;
            samples+=1.;
            arm=float2(-.737*arm.x-.675*arm.y,.675*arm.x-.737*arm.y);
        }
        beam+=lit;
        trans*=1.-lost;
    }
    float shafts=1.;
    if (canopy) {
        float open=beam/max(.00001,1.-trans);
        float edge=smoothstep(.045,.66,blocked/max(1.,samples));
        shafts+=low*(1.71*edge+.58*saturate((1.-open)*3.));
        beam+=low*1.76*filtered;
    }
    color=scattering*(1.-trans)+sunlightFog*beam*shafts;
    color+=lightingStyle().w*lampHaze(camera,dir,distance,lighting[4+tileAt(at.xy,at.z)*5],mist*(water ? .064 : .82));
    return float4(color,water ? 1. : trans);
}
[shader("compute")]
[numthreads(8,8,1)]
void inscatter(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    uint3 first;
    if (!tilePixel(group,lane*2,first)) return;
    // 有孔的分块不依赖左上角可见。只从同眼的实际可见射线中挑一个样本。
    uint3 at=first;
    if (frame[13].z>0. && !covered(first.xy,first.z)) {
        bool ok=false;
        for (uint i=1;i<4;i++) {
            at.xy=first.xy+uint2(i&1,i>>1);
            if (validPixel(int2(at.xy),at.z)) { ok=true; break; }
        }
        if (!ok) return;
    }
    uint2 q=first.xy/2;
    float seed=frac(52.982*frac(dot(float2(q),float2(.06711,.005837)))+.618*frame[48].y);
    volume[uint3(q,first.z)]=integrate(at,seed);
}
