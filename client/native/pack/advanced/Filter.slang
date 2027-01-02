#include "Frame.slangh"
#include "Atmosphere.slangh"
#include "Water.slangh"
[[vk::binding(1)]] Texture2DArray<float4> guide;
[[vk::binding(2)]] Texture2DArray<float4> direct;
[[vk::binding(3)]] Texture2DArray<float4> diffuse;
[[vk::binding(4)]] Texture2DArray<float4> glossy;
[[vk::binding(5)]] Texture2DArray<float2> motion;
[[vk::binding(6)]] Texture2DArray<float4> prevGuide;
[[vk::binding(7)]] Texture2DArray<float4> prevDiffuse;
[[vk::binding(8)]] Texture2DArray<float4> prevGloss;
[[vk::binding(9)]] Texture2DArray<float4> prevMoments;
[[vk::binding(11)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> diffuseHistory;
[[vk::binding(12)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> glossHistory;
[[vk::binding(13)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> moments;
[[vk::binding(15)]] Texture2DArray<float4> reprojection;
[[vk::binding(16)]] Texture2DArray<float4> pigment;
[[vk::binding(17)]] Texture2DArray<float4> volume;
[[vk::binding(18)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> composite;
[[vk::binding(19)]] Texture2DArray<float4> statistics;
[[vk::binding(20)]] Texture2DArray<float4> current;
[[vk::binding(21)]] Texture2DArray<float4> prevStable;
[[vk::binding(22)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> resolved;
[[vk::binding(23)]] SamplerState linearClamp;
[[vk::binding(25)]] Texture2DArray<float4> illumOpen;
[[vk::binding(26)]] Texture2DArray<float4> rawGloss;
[[vk::binding(24)]] RWStructuredBuffer<uint> counts;
[[vk::binding(27)]] [[vk::image_format("r8")]] RWTexture2DArray<float> response;

#include "Aerial.slangh"

float2 prevPixel(uint3 at,float depth) {
    float2 delta=depth<=0. && frame[51].w>=0. ? float2(0.) : jitter()-frame[51].xy;
    return float2(at.xy)+.5+motion.Load(int4(at,0))+delta;
}
bool usable(uint3 at, float4 g, int4 old) {
    if (frame[48].z==0. || !validPixel(old.xy,at.z)) return false;
    float4 before=prevGuide.Load(old);
    if (before.w!=g.w) return false;
    if (g.z<=0.) return true;
    float expected = g.w<0. ? g.z : reprojection.Load(int4(at,0)).z;
    return abs(before.z-expected)<max(.065,expected*.025) && dot(decodeN(before.xy),decodeN(g.xy))>.91;
}
[shader("compute")]
[numthreads(16,16,1)]
void temporal(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    uint3 at;
    if (!locate(group,lane,at)) return;
    int4 p=int4(at,0);
    float4 g=guide.Load(p);
    float4 a=float4(diffuse.Load(p).rgb,direct.Load(p).w);
    float4 b=glossy.Load(p);
    int4 old=int4(int2(floor(prevPixel(at,g.z))),at.z,0);
    float y=luma(a.rgb+b.rgb);
    float4 stats=float4(y,y*y,1.,0.);
    if (abs(frame[51].w)==1. && usable(at,g,old)) {
        float4 prev=prevMoments.Load(old);
        float variance=max(0.,prev.y-prev.x*prev.x);
        float trust=saturate(1.-abs(y-prev.x)/(.42+prev.x+3.*sqrt(variance)));
        float age=clamp(1.+prev.z*max(.25,trust),1.,max(1.,filterSettings().z));
        float w=1.-rcp(age);
        if (g.z<=0.) w=min(w,.69);
        if (g.w==-2.) w=min(w,.65);
        stats=float4(lerp(stats.xy,prev.xy,w),age,trust);
        float4 pa=prevDiffuse.Load(old), pb=prevGloss.Load(old);
        // 只对同一命中面累积镜面，用较短历史跟随掠射角变化。
        float glossTrust=saturate(1.-abs(pb.w-b.w)/(.23+.19*b.w));
        float reflectWeight=glossTrust/(1.+.063*length(motion.Load(p)));
        b.rgb=lerp(b.rgb,pb.rgb,min(.82,w)*reflectWeight);
        a.rgb=lerp(a.rgb,pa.rgb,w);
        a.w=lerp(a.w,pa.w,min(.86,w));
    }
    if (frame[14].x>0.) InterlockedAdd(counts[at.z*8+6],1);
    diffuseHistory[at]=a;
    glossHistory[at]=b;
    moments[at]=stats;
}

[shader("compute")]
[numthreads(16,16,1)]
void spatial(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    uint3 at;
    if (!locate(group,lane,at)) return;
    int4 p=int4(at,0);
    float4 g=guide.Load(p);
    if (frame[48].w==22.) { composite[at]=0.; return; }
    float4 key=direct.Load(p);
    bool filter=abs(frame[51].w)==1.;
    float3 direction=worldRay(float2(at.xy)+.5+jitter(),at.z);
    if (g.z<=0.) {
        float4 cloud=filter ? diffuse.Load(p) : illumOpen.Load(p);
        // 只对云的预乘散射和透射率收敛，避免太阳和远处星点受邻域模糊。
        if (filter && rays().w>=6. && cloud.a<.9998) {
            float4 sum=cloud;
            float weight=1.;
            for (int i=0;i<4;i++) {
                int2 q=p.xy+int2(int(i==0)-int(i==1),int(i==2)-int(i==3));
                if (!validPixel(q,at.z)) continue;
                int4 addr=int4(q,at.z,0);
                if (guide.Load(addr).w!=-1.) continue;
                float4 other=diffuse.Load(addr);
                float w=.46/(1.+5.*abs(other.a-cloud.a));
                sum+=w*other;
                weight+=w;
            }
            cloud=sum/weight;
        }
        float3 sky=rainBow(key.rgb*cloud.a+cloud.rgb,direction);
        composite[at]=float4(aerial(at,sky,direction,0.,1.),0.);
        return;
    }
    float4 a=filter ? diffuse.Load(p) : float4(illumOpen.Load(p).rgb,key.w);
    float4 b=filter ? glossy.Load(p) : rawGloss.Load(p);
    float4 s=filter ? statistics.Load(p) : float4(0.);
    float variance=max(0.,s.y-s.x*s.x);
    float sigma=.17+2.*sqrt(variance)+.22/max(1.,s.z);
    int radius=filter ? int(filterSettings().y) : 0;
    // 收敛后的漫反射缩小核。半径二只取圆内邻域，避免为四角的低贡献重复读历史。
    if (radius>=2 && s.z>=6. && variance<.0021 && g.w!=-2.) radius=1;
    float wa=1., wb=1.;
    float3 normal=decodeN(g.xy);
    for (int y=-radius;y<=radius;y++) for (int x=-radius;x<=radius;x++) {
        int d2=x*x+y*y;
        if (d2==0 || d2>max(2,radius*radius)) continue;
        int2 q=p.xy+int2(x,y);
        if (!validPixel(q,at.z)) continue;
        int4 addr=int4(q,at.z,0);
        float4 ng=guide.Load(addr);
        if (ng.w!=g.w || abs(ng.z-g.z)>.09+.03*g.z) continue;
        float4 nb=glossy.Load(addr);
        float delta=abs(statistics.Load(addr).x-s.x);
        float align=saturate(dot(normal,decodeN(ng.xy)));
        float w=exp2(-.51*float(d2)-delta/sigma+(align-1.)*52.);
        float wg=w*exp2(-abs(nb.w-b.w)/(.22+.12*b.w));
        a+=w*diffuse.Load(addr);
        b.rgb+=wg*nb.rgb;
        wa+=w; wb+=wg;
    }
    a/=wa;
    b.rgb/=wb;
    float4 base=pigment.Load(p);
    float3 c=key.rgb*a.a+base.rgb*(a.rgb+base.w)+b.rgb;
    float openSky=illumOpen.Load(p).w;
    c=aerial(at,c,direction,g.z,saturate(abs(openSky)));
    // 复用合成结果的 alpha 表示响应强度。粒子通过正常混合累加自己的覆盖率。
    float opacity=g.w==-2. ? .146 : g.w==-3. ? .042 : openSky<0. ? .113 : 0.;
    composite[at]=float4(clamp(c,0.,128.),opacity);
}

float3 toChroma(float3 c) {
    return float3(.25*c.r+.5*c.g+.25*c.b,.5*(c.r-c.b),.5*c.g-.25*(c.r+c.b));
}
float3 toLinear(float3 v) {
    return float3(v.x+v.y-v.z,v.x+v.z,v.x-v.y-v.z);
}
[shader("compute")]
[numthreads(16,16,1)]
void antialias(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    uint3 at;
    if (!locate(group,lane,at)) return;
    int4 p=int4(at,0);
    float4 g=guide.Load(p);
    float2 xy=prevPixel(at,g.z);
    float4 sampleNow=current.Load(p);
    float3 color=sampleNow.rgb;
    if (frame[48].w!=22. && frame[51].w>=0. && any(jitter()!=0.) && usable(at,g,int4(int2(floor(xy)),at.z,0))) {
        float3 lo=toChroma(color),hi=lo;
        float3 sum=0.,squared=0.;
        float count=0.;
        for (int y=-1;y<=1;y++) for (int x=-1;x<=1;x++) {
            int2 q=p.xy+int2(x,y);
            if (!validPixel(q,at.z)) continue;
            float3 sampleColor=toChroma(current.Load(int4(q,at.z,0)).rgb);
            sum+=sampleColor;
            squared+=sampleColor*sampleColor;
            count+=1.;
            lo=min(lo,sampleColor);
            hi=max(hi,sampleColor);
        }
        float4 history;
        if (frame[13].z>0.) history=prevStable.Load(int4(int2(floor(xy)),at.z,0));
        else history=prevStable.SampleLevel(linearClamp,float3(xy/frame[8].zw,at.z),0.);
        float3 mean=sum/count;
        float3 bounds=1.57*sqrt(max(0.,squared/count-mean*mean))+.002;
        float3 clipped=max(0.,toLinear(clamp(toChroma(history.rgb),max(lo,mean-bounds),min(hi,mean+bounds))));
        float motionLength=length(motion.Load(p));
        float reactive=abs(luma(clipped)-luma(color))/(.3+luma(color));
        float w=.885/(1.+.031*motionLength+.65*reactive);
        // 快速下落的细线和刚显露的背景减少复用，保留静止地形及云的完整历史。
        float responseRate=max(sampleNow.a,history.a);
        w*=1.-min(.81,responseRate*1.62);
        color=lerp(color,clipped,w);
    }
    resolved[at]=float4(color,sampleNow.a);
}
// 外部超分直接读取合成颜色，不运行第二遍 TAA。按未抖动的像素中心输出逐眼响应图。
[shader("compute")]
[numthreads(16,16,1)]
void prepareSR(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    uint3 at;
    if (!locate(group,lane,at)) return;
    float2 uv=(float2(at.xy)+.5-jitter())/frame[8].zw;
    float weight=current.SampleLevel(linearClamp,float3(uv,at.z),0.).a;
    response[at]=saturate(weight*1.68);
}
