// 独立视图上下文，使用宿主当前命令缓冲，不跨队列、不读回。
#define MW_RECONSTRUCT_EXPORT
#include "shared.hpp"
#include "RenderPass.h"
#include <windows.h>
#include <xess/xess_vk.h>
#include <cstdio>
#include <cstring>
#include <memory>
#include <stdexcept>

thread_local LightingFrame* current{};
extern "C" __declspec(dllexport) void mwLightingFrame(LightingFrame* input,LightingStage stage) {
    current=stage==LightingStage::Record ? input : nullptr;
    if (input && input->window) bridge::pace(input,stage);
}

namespace {
template<class T> T get(const char* name) {
    auto fn=GetProcAddress(GetModuleHandleW(L"libxess.dll"),name);
    if (!fn) throw std::runtime_error(name);
    return reinterpret_cast<T>(fn);
}
#define API(f) get<decltype(&f)>(#f)
struct Upscale {
    decltype(&xessDestroyContext) close=API(xessDestroyContext);
    decltype(&xessVKExecute) run=API(xessVKExecute);
    xess_context_handle_t handle{};
    VkDevice device{};
    VkExtent2D output{};
    uint32_t percent{};
    bool reset=true;
    ~Upscale() { if (handle) close(handle); }
};
void check(xess_result_t rc,const char* where) {
    if (rc<0) {
        std::fprintf(stderr,"Upscale %s failed (%d)\n",where,int(rc));
        throw std::runtime_error(where);
    }
}

int32_t prepare(const StudioRenderCreate* c,void** out) try {
    if (!c || !out || c->size<sizeof(*c) || c->abi!=1 || c->viewCount!=1 || !c->views ||
        c->views[0].portCount!=5 || !c->views[0].ports) return STUDIO_PASS_INCOMPATIBLE;
    if (c->configWords!=1 || !c->config) return STUDIO_PASS_INCOMPATIBLE;
    auto percent=c->config[0];
    if (percent<34 || percent>100) return STUDIO_PASS_INCOMPATIBLE;
    auto ports=c->views[0].ports;
    constexpr VkFormat fmt[]={VK_FORMAT_R16G16B16A16_SFLOAT,VK_FORMAT_R32_SFLOAT,
        VK_FORMAT_R16G16_SFLOAT,VK_FORMAT_R8_UNORM,VK_FORMAT_R16G16B16A16_SFLOAT};
    const char* names[]={"color","depth","motion","response","result"};
    for (size_t i=0;i<5;i++) {
        auto& p=ports[i];
        if (std::strcmp(names[i],p.name) || p.format!=fmt[i] ||
            p.access!=(i==4?STUDIO_PASS_WRITE:STUDIO_PASS_SAMPLE) || !p.extent.width || !p.extent.height ||
            (i<4 && (p.extent.width!=ports[0].extent.width || p.extent.height!=ports[0].extent.height)))
            return STUDIO_PASS_INCOMPATIBLE;
    }
    // 构建同尺寸候选图不新建第二份历史。在提交线程上切换，并明确通知新图重置。
    static thread_local std::weak_ptr<Upscale> previous[2];
    unsigned eye=std::strcmp(c->views[0].id,"eye1")==0;
    auto extent=ports[4].extent;
    if (auto cached=previous[eye].lock();cached && cached->device==c->device && cached->percent==percent &&
        cached->output.width==extent.width && cached->output.height==extent.height) {
        *out=new std::shared_ptr<Upscale>(cached);
        return STUDIO_PASS_OK;
    }
    auto s=std::make_shared<Upscale>();
    s->device=c->device;
    s->percent=percent;
    s->output={extent.width,extent.height};
    check(API(xessVKCreateContext)(c->instance,c->physicalDevice,c->device,&s->handle),"context");
    check(API(xessForceLegacyScaleFactors)(s->handle,true),"scale");
    xess_vk_init_params_t init{};
    init.outputResolution={ports[4].extent.width,ports[4].extent.height};
    // UI 指定真实输入尺寸。在运行库给出的合法区间里选最接近的质量模型。
    uint64_t best=UINT64_MAX;
    for (auto mode:{XESS_QUALITY_SETTING_AA,XESS_QUALITY_SETTING_ULTRA_QUALITY,
                    XESS_QUALITY_SETTING_QUALITY,XESS_QUALITY_SETTING_BALANCED,
                    XESS_QUALITY_SETTING_PERFORMANCE,XESS_QUALITY_SETTING_ULTRA_PERFORMANCE}) {
        xess_2d_t optimal{},lo{},hi{};
        if (API(xessGetOptimalInputResolution)(s->handle,&init.outputResolution,mode,&optimal,&lo,&hi)<0) continue;
        auto input=ports[0].extent;
        if (input.width<lo.x || input.width>hi.x || input.height<lo.y || input.height>hi.y) continue;
        uint64_t delta=uint64_t(std::abs(int64_t(input.width)-optimal.x))+std::abs(int64_t(input.height)-optimal.y);
        if (delta<best) {best=delta;init.qualitySetting=mode;}
    }
    if (best==UINT64_MAX) throw std::runtime_error("Unsupported input percentage");
    init.initFlags=XESS_INIT_FLAG_ENABLE_AUTOEXPOSURE|XESS_INIT_FLAG_RESPONSIVE_PIXEL_MASK;
    check(API(xessVKInit)(s->handle,&init),"init");
    std::fprintf(stderr,"Upscale ready %s %ux%u -> %ux%u\n",c->views[0].id,ports[0].extent.width,
                 ports[0].extent.height,ports[4].extent.width,ports[4].extent.height);
    previous[eye]=s;
    *out=new std::shared_ptr<Upscale>(std::move(s));
    return STUDIO_PASS_OK;
} catch (const std::exception& e) {
    std::fprintf(stderr,"Upscale setup rejected: %s\n",e.what());
    return STUDIO_PASS_INCOMPATIBLE;
}

int32_t record(void* context,const StudioRenderRecord* r) {
    if (!current || !context || !r || r->viewCount!=1 || r->views[0].portCount!=5) return STUDIO_PASS_FAILED;
    auto& s=**static_cast<std::shared_ptr<Upscale>*>(context);
    auto& v=r->views[0];
    auto make=[&](unsigned index) {
        auto& p=v.ports[index];
        return xess_vk_image_view_info{p.view,p.image,p.range,p.format,p.extent.width,p.extent.height};
    };
    xess_vk_execute_params_t x{};
    x.colorTexture=make(0);
    x.depthTexture=make(1);
    x.velocityTexture=make(2);
    x.responsivePixelMaskTexture=make(3);
    x.outputTexture=make(4);
    x.inputWidth=x.colorTexture.width;
    x.inputHeight=x.colorTexture.height;
    x.jitterOffsetX=current->x;
    x.jitterOffsetY=current->y;
    x.exposureScale=1.f;
    x.resetHistory=current->reset || v.reset || s.reset;
    auto rc=s.run(s.handle,r->commands,&x);
    if (rc<0) {
        std::fprintf(stderr,"Upscale execute failed (%d)\n",int(rc));
        return STUDIO_PASS_FAILED;
    }
    return STUDIO_PASS_OK;
}
void commit(void* p,const StudioRenderCommit* c) { (*static_cast<std::shared_ptr<Upscale>*>(p))->reset=!c->submitted; }
void destroy(void* p) { delete static_cast<std::shared_ptr<Upscale>*>(p); }
const StudioRenderPassApi sr{sizeof(StudioRenderPassApi),1,"upscale",1,1,STUDIO_PASS_SINGLE,1,1,3,
    256ull<<20,8ull<<20,prepare,record,commit,destroy,nullptr};
}
extern "C" __declspec(dllexport) const StudioRenderPassApi* studioRenderPassByName(uint32_t abi,const char* name) {
    return abi==1 && name && std::strcmp(name,sr.name)==0 ? &sr : nullptr;
}
