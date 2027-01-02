// 可选的设备特性与呈现适配。不解析自定义包路径，也不从系统搜索路径取运行库。
#include "host.hpp"
#include "plans.hpp"
#include "core/Digest.hpp"
#include "core/Document.hpp"
#include <algorithm>
#include <cstring>
#ifdef MW_RECONSTRUCTION
#include <xess/xess_vk.h>
#endif

namespace desktop {
#ifdef MW_RECONSTRUCTION
namespace {
struct Pinned {
    HANDLE lock=INVALID_HANDLE_VALUE;
    HMODULE dll{};
    ~Pinned() {
        if (dll) FreeLibrary(dll);
        if (lock!=INVALID_HANDLE_VALUE) CloseHandle(lock);
    }
    void open(const std::filesystem::path& folder) {
        auto file=folder/"reconstruction/libxess.dll";
        lock=CreateFileW(file.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,0,nullptr);
        ensure(lock!=INVALID_HANDLE_VALUE,"Missing upscale runtime");
        auto bytes=core::Document::readSource(file,128u<<20);
        ensure(assets::hexDigest(std::as_bytes(std::span(bytes)))==
            "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7","Upscale runtime digest mismatch");
        ensure(!GetModuleHandleW(L"libxess.dll"),"Upscale runtime name already in use");
        dll=LoadLibraryExW(file.c_str(),nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
        ensure(dll!=nullptr,"Cannot open upscale runtime");
    }
    template<class T> T get(const char* name) {
        auto p=GetProcAddress(dll,name);
        ensure(p!=nullptr,"Incomplete upscale runtime");
        return reinterpret_cast<T>(p);
    }
};
void append(std::vector<const char*>& to, const char* const* names, uint32_t count) {
    for (uint32_t i=0;i<count;i++)
        if (std::ranges::none_of(to,[&](auto s){return !std::strcmp(s,names[i]);})) to.push_back(names[i]);
}
}
#endif

void Display::device(DeviceBootstrap& boot, bool validate, const std::filesystem::path& folder) {
#ifdef MW_RECONSTRUCTION
    Pinned runtime;
    if (upscale) {
        runtime.open(folder);
        uint32_t count{},api{};
        const char* const* names{};
        auto instance=runtime.get<decltype(&xessVKGetRequiredInstanceExtensions)>("xessVKGetRequiredInstanceExtensions");
        ensure(!instance(&count,&names,&api) && api<=VK_API_VERSION_1_4,"Unsupported upscale instance");
        append(boot.instanceExtensions,names,count);
        boot.createDevice=[&](VkPhysicalDevice gpu,VkDeviceCreateInfo& ci,VkDevice& result) {
            auto ext=runtime.get<decltype(&xessVKGetRequiredDeviceExtensions)>("xessVKGetRequiredDeviceExtensions");
            auto features=runtime.get<decltype(&xessVKGetRequiredDeviceFeatures)>("xessVKGetRequiredDeviceFeatures");
            const char* const* required{};
            uint32_t n=0;
            ensure(!ext(dev.instance,gpu,&n,&required),"Unsupported upscale adapter");
            std::vector<const char*> all(ci.ppEnabledExtensionNames,ci.ppEnabledExtensionNames+ci.enabledExtensionCount);
            append(all,required,n);
            VkPhysicalDeviceFeatures2 base{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2};
            base.features=*ci.pEnabledFeatures;
            // SDK 会追加 1.3 特性表，不能同时串入两份已提升到核心的独立结构。
            auto sync=static_cast<const VkPhysicalDeviceSynchronization2Features*>(ci.pNext);
            ensure(sync && sync->sType==VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES,
                   "Review renderer synchronization features");
            auto drawing=static_cast<const VkPhysicalDeviceDynamicRenderingFeatures*>(sync->pNext);
            ensure(drawing && drawing->sType==VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DYNAMIC_RENDERING_FEATURES,
                   "Review renderer dynamic rendering features");
            VkPhysicalDeviceVulkan13Features core{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES};
            core.dynamicRendering=drawing->dynamicRendering;
            core.synchronization2=sync->synchronization2;
            core.pNext=drawing->pNext;
            base.pNext=&core;
            void* chain=&base;
            ensure(!features(dev.instance,gpu,&chain),"Missing upscale features");
            auto info=ci;
            info.pEnabledFeatures=nullptr;
            info.pNext=chain;
            info.enabledExtensionCount=uint32_t(all.size());
            info.ppEnabledExtensionNames=all.data();
            check(vkCreateDevice(gpu,&info,nullptr,&result),"Create upscale device");
        };
    }
#endif
    dev.init(boot,validate,UINT32_MAX,14,requestQuery);
}

void Advanced::module(const MwConfig& c, Display& display, unsigned disabled) {
#ifdef MW_RECONSTRUCTION
    if (!active) return;
    auto requested=[](const char* key) {
        auto value=std::getenv(key);
        return value && !std::strcmp(value,"1");
    };
    bool full=!c.visibility.bytes;
    bool wantSR=managed ? upscale : requested("MW_NATIVE_SR");
    bool wantFG=managed ? generate : requested("MW_NATIVE_FG");
    upscale=display.upscale=full && wantSR && !(disabled&1);
    generate=display.proxy=full && wantFG && c.hwnd && !(c.flags&MW_DUAL) && !(disabled&2);
    if (wantFG && !generate)
        std::fprintf(stderr,"Frame generation off: requires a compatible unmasked mono window\n");
    if (wantSR && !upscale)
        std::fprintf(stderr,"Upscale off: using native resolution\n");
    hwnd=c.hwnd;
    vsync=(c.flags&MW_VSYNC)!=0;
#endif
}

void Advanced::describe(Flight& slot) {
    auto& f=slot.reconstruction;
    auto& v=frame;
    for (int i=0;i<3;i++) {
        auto row=v[16+i];
        for (int j=0;j<3;j++) f.view[j*4+i]=row[j];
        f.view[12+i]=row[3]+row[0]*v[0][3]+row[1]*v[1][3]+row[2]*v[7][2];
    }
    f.view[15]=1;
    auto t=v[19];
    float depth=v[2][3]/(v[2][3]-.035f);
    f.projection[0]=2.f/(t[0]+t[1]);
    f.projection[5]=2.f/(t[2]+t[3]);
    f.projection[8]=(t[0]-t[1])/(t[0]+t[1]);
    f.projection[9]=(t[2]-t[3])/(t[2]+t[3]);
    f.projection[10]=depth;
    f.projection[11]=1;
    f.projection[14]=-.035f*depth;
    f.x=-v[49][0];
    f.y=-v[49][1];
    f.reset=!v[48][2];
    f.milliseconds=std::clamp(v[14][1]*1000.f,0.f,250.f);
    f.enabled=!f.reset && v[7][0]>0.f && f.milliseconds>0.f && f.milliseconds<250.f;
}

std::string Advanced::variant(bool dual,bool trace) const {
    return std::string("aurora")+(dual ? "_pair" : "")+(trace ? "" : "_raster")+
           (upscale ? "_sr" : "")+(generate ? "_fg" : "");
}
const char* Advanced::planDigest(bool dual) const {
#ifdef MW_RECONSTRUCTION
    if (generate) {
        if (upscale) return query ? aurora_sr_fg_digest : aurora_raster_sr_fg_digest;
        return query ? aurora_fg_digest : aurora_raster_fg_digest;
    }
    if (upscale) return query ? (dual ? aurora_pair_sr_digest : aurora_sr_digest)
                              : (dual ? aurora_pair_raster_sr_digest : aurora_raster_sr_digest);
#endif
#ifdef MW_ADVANCED
    return query ? (dual ? aurora_pair_digest : aurora_digest)
                 : (dual ? aurora_pair_raster_digest : aurora_raster_digest);
#else
    return nullptr;
#endif
}
}
