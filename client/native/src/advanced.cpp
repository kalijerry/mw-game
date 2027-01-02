// 可选图的帧历史与相机。只有已提交的真实帧可以成为下一帧的输入。
#include "host.hpp"
#include "plans.hpp"
#include <algorithm>
#include <cmath>
#include <cerrno>
#include <cstring>

namespace desktop {
namespace {
constexpr const char* outputs[]={"guide","diffuseHistory","glossHistory","moments","stable"};
float halton(uint32_t n,uint32_t radix) {
    float result=0, weight=1;
    while (n) { weight/=radix; result+=float(n%radix)*weight; n/=radix; }
    return result-.5f;
}
}

void Advanced::openDetail() {
    auto file=_wgetenv(L"MW_NATIVE_DETAIL");
    if (!active || !file || !*file) return;
    std::filesystem::path path(file);
    for (unsigned n=0; n<1024; ++n) {
        auto dest=n ? path.parent_path() / (path.stem().wstring()+L"-"+std::to_wstring(n)+path.extension().wstring()) : path;
        detail.reset(_wfopen(dest.c_str(),L"wx"));
        if (detail) return;
        if (errno!=EEXIST) break;
    }
    std::fprintf(stderr,"Cannot create lighting diagnostics file\n");
}

void Advanced::configure(Display& display) {
#ifdef MW_ADVANCED
    auto enabled=[](const char* key,bool fallback=false) {
        auto s=std::getenv(key);
        return s ? !std::strcmp(s,"1") : fallback;
    };
    auto number=[](const char* key,float fallback,float lo,float hi) {
        auto s=std::getenv(key);
        if (!s) return fallback;
        char* end=nullptr;
        float n=std::strtof(s,&end);
        return std::isfinite(n) && end!=s && !*end && n>=lo && n<=hi ? n : fallback;
    };
    auto pack=std::getenv("MW_NATIVE_PACK");
    active=!pack || !std::strcmp(pack,"advanced");
    if (!active) return;
    appearance();
    quality=unsigned(number("MW_NATIVE_QUALITY",3,0,5));
    debug=unsigned(number("MW_NATIVE_DEBUG",0,0,22));
    exposure=number("MW_NATIVE_EXPOSURE",1,.125f,8);
    denoise=enabled("MW_NATIVE_DENOISE",true);
    taa=enabled("MW_NATIVE_TAA",true);
    developer=enabled("MW_NATIVE_DEV");
    display.advanced=true;
    display.scale=uint32_t(number("MW_NATIVE_SCALE",100,50,100));
    display.percent=uint32_t(number("MW_NATIVE_SR_PERCENT",67,34,100));
    display.wantHDR=enabled("MW_NATIVE_HDR");
    display.requestQuery=quality>=2 && enabled("MW_NATIVE_RAYQUERY",true);
#endif
}

// 在宿主填入视口尺寸、分块参数和计数开关之前，取出预留位置的环境数据。
void Advanced::environment(const MwFrame& f) {
    auto& v=f.view;
    std::copy_n(v[13],3,frame[52]);
    frame[52][3]=v[8][2];
    float sky[]={v[8][3],v[11][2],v[14][0],v[14][3]};
    constexpr float defaults[]={0.f,.5f,.5f,.5f};
    for (unsigned i=0;i<4;i++) {
        ensure(std::isfinite(frame[52][i]),"Invalid water or weather parameters");
        frame[53][i]=sky[i]>=0.f && sky[i]<=1.f ? sky[i] : defaults[i];
    }
}

void Advanced::prepare(Flight& slot,const MwFrame& f,const Views& views) {
    auto output=views.output;
    slot.preset=quality;
    slot.debug=debug;
    slot.query=query;
    slot.taa=taa && !upscale;
    slot.denoise=denoise;
    std::copy_n(views.active,2,slot.visible);
    auto& v=f.view;
    auto& previous=frame;
    float cosine=0, distance=0;
    for (size_t i=0;i<3;i++) {
        cosine+=previous[2][i]*v[2][i];
        distance+=std::abs(previous[15][i]-v[15][i]);
    }
    float projection=0.f;
    for (uint32_t i=0;i<views.eyes;i++) for (size_t j=0;j<4;j++) {
        int k=19+4*i;
        projection=std::max(projection,std::abs(previous[k][j]-v[k][j]));
    }
    slot.resetReason=!history ? invalid :
        f.delta.world!=world ? "world" : f.frame!=number+1 ? "skipped" :
        previous[11][3]!=v[11][3] ? "immersion" : cosine<=.78f ? "turn" :
        distance>=.01f ? "origin" : projection>=.1f ? "projection" :
        v[14][1]<0.f || v[14][1]>=.25f || std::abs(previous[6][0]-v[6][0])>=.5f ? "time" :
        std::abs(v[3][3]-previous[3][3])>=.18f || std::abs(v[5][1]-previous[5][1])>.12f ? "lighting" : "";
    bool reuse=!*slot.resetReason;
    slot.reused=reuse;
    if (detail) {
        slot.revision=revision;
        slot.overrides=overrides;
        slot.exposure=exposure;
    }
    std::memcpy(frame+24,reuse ? frame : v,sizeof(f.view));
    std::memcpy(frame,v,sizeof(f.view));
    frame[48][0]=float(quality);
    frame[48][1]=float(ordinal%1024);
    frame[48][2]=reuse ? 1.f : 0.f;
    frame[48][3]=float(debug);
    frame[51][0]=frame[49][0];
    frame[51][1]=frame[49][1];
    frame[51][2]=exposure;
    frame[51][3]=upscale ? (denoise ? -1.f : -2.f) : (denoise ? 1.f : 0.f);
    frame[49][0]=taa || upscale ? halton(ordinal%16+1,2) : 0.f;
    frame[49][1]=taa || upscale ? halton(ordinal%16+1,3) : 0.f;
    frame[49][2]=float(output.width);
    frame[49][3]=float(output.height);
    frame[50][0]=f.capture ? 1.f : 0.f;
    frame[50][1]=!upscale && views.size.width!=views.output.width ? 1.f : 0.f;
    frame[50][2]=std::any_of(look.begin(),look.end(),[](float value){ return value>=0.f; }) ? 1.f : 0.f;
    if (frame[50][2]) std::memcpy(frame+54,look.data(),sizeof(look));
    frame[50][3]=hdr ? 1.f : 0.f;
    auto rows=items<Record>(f.objects);
    // 相机旋转时实例表通常不变。只有行身份不同才需要重排历史，平时直接引用上一帧的表。
    sameObjects=objects.size()==rows.size() &&
        (rows.empty() || !std::memcmp(objects.data(),rows.data(),rows.size_bytes()));
    std::span<const Record> prior=rows;
    if (reuse && !sameObjects) {
        const size_t n=std::min(objects.size(),rows.size());
        bool mapped=objects.size()!=rows.size();
        if (mapped) remapped.assign(rows.begin(),rows.end());
        for (size_t i=0;i<n;i++) {
            auto& o=objects[i];
            bool same=o.vertex==rows[i].vertex && o.index==rows[i].index && o.length==rows[i].length;
            if (!mapped && !same) {
                remapped.assign(objects.begin(),objects.end());
                mapped=true;
            }
            if (mapped) remapped[i]=same ? o : rows[i];
        }
        prior=mapped ? remapped : objects;
    }
    auto& b=slot.local[0];
    if (!b || b->bytes<sizeof(frame))
        b=std::make_shared<Buffer>(slot.dev.buffer(sizeof(frame),VK_BUFFER_USAGE_STORAGE_BUFFER_BIT,true));
    b->write(frame,sizeof(frame));
    if (upscale || generate) describe(slot);
    auto bytes=slot.local[1]->bytes;
    if (!slot.prior || slot.prior->bytes<bytes) {
        slot.prior=std::make_shared<Buffer>(slot.dev.buffer(bytes,VK_BUFFER_USAGE_STORAGE_BUFFER_BIT,true));
        slot.oldRows.clear();
    }
    auto data=std::as_bytes(std::span(prior));
    size_t first=0, shared=std::min(slot.oldRows.size(),data.size());
    if (shared && !std::memcmp(slot.oldRows.data(),data.data(),shared)) first=shared;
    else for (size_t n : {sizeof(Record)*64,sizeof(Record)})
        while (first+n<=shared && !std::memcmp(slot.oldRows.data()+first,data.data()+first,n)) first+=n;
    if (first<data.size()) {
        slot.oldRows.resize(data.size());
        std::memcpy(slot.oldRows.data()+first,data.data()+first,data.size()-first);
        slot.prior->write(data.data()+first,data.size()-first,first);
    }
    slot.bytes+=sizeof(frame)+data.size()-first;
}

void Advanced::accept(const MwFrame& f) {
    auto rows=items<Record>(f.objects);
    if (!sameObjects) objects.assign(rows.begin(),rows.end());
    history=true;
    world=f.delta.world;
    number=f.frame;
    ++ordinal;
}

void Advanced::initial(Device& dev,const Views& views,Session& session,Unit unit,std::span<HostValue> values) {
    history=false;
    invalid="graph";
    ordinal=0;
    blank=std::make_shared<Image>(dev.arrayImage(views.size,VK_FORMAT_R16G16B16A16_SFLOAT,
        VK_IMAGE_USAGE_SAMPLED_BIT|VK_IMAGE_USAGE_TRANSFER_DST_BIT,views.eyes));
    dev.immediate([&](VkCommandBuffer cmd) {
        blank->to(cmd,VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL);
        VkImageSubresourceRange all{VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,views.eyes};
        VkClearColorValue zero{};
        vkCmdClearColorImage(cmd,blank->handle,blank->layout,&zero,1,&all);
        blank->to(cmd,VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
    },*blank);
    auto& plan=session.plan(unit);
    auto blankId=Buffer::freshIdentity();
    values[10].source=session.source("main/priorObjects");
    values[10].input.port=plan.input("priorObjects");
    for (size_t i=0;i<std::size(outputs)-size_t(upscale);i++) {
        auto& value=values[11+i];
        auto name=std::string("prev_")+outputs[i];
        value.source=session.source("main/"+name);
        auto& in=value.input;
        in={};
        in.port=plan.input(name);
        in.select=Select::Submitted;
        in.lease=blank;
        in.semantic=wire::RenderSemantic::Linear;
        in.sample={blank->handle,blank->view,VK_IMAGE_VIEW_TYPE_2D_ARRAY,blank->format,
                   views.size,VK_IMAGE_ASPECT_COLOR_BIT,views.eyes,1};
        auto point=dev.submittedPoint();
        in.producer={dev.graphQueue(),{VK_PIPELINE_STAGE_2_COPY_BIT,VK_ACCESS_2_TRANSFER_WRITE_BIT},
                     point.value,blankId,1,point};
    }
}

void Advanced::publish(Session& session,Unit unit,Receipt receipt,std::span<HostValue> values) {
    const auto& plan=session.plan(unit);
    for (size_t i=0;i<std::size(outputs)-size_t(upscale);i++) {
        auto& input=values[11+i].input;
        input=session.publish(unit,receipt,plan.output(outputs[i]),input.port);
    }
    blank.reset();
}
}
