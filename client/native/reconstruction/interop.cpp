// 适配器按 LUID 精确匹配。每槽每资源只创建并导入一次，两个时间线各自单写。
#include "interop.hpp"

namespace bridge {
namespace {
DXGI_FORMAT format(VkFormat f) {
    switch (f) {
    case VK_FORMAT_R8G8B8A8_UNORM: return DXGI_FORMAT_R8G8B8A8_UNORM;
    case VK_FORMAT_R16G16B16A16_SFLOAT: return DXGI_FORMAT_R16G16B16A16_FLOAT;
    case VK_FORMAT_R32_SFLOAT: return DXGI_FORMAT_R32_FLOAT;
    case VK_FORMAT_R16G16_SFLOAT: return DXGI_FORMAT_R16G16_FLOAT;
    default: throw std::runtime_error("Unsupported shared format");
    }
}
}
void Presenter::release() {
    start.release();
    finish.release();
    for (auto& s : slots) for (auto& h : s.handle) h.release();
}
void Presenter::open(const StudioSubmitCreate& c,StudioSubmitImports& out) {
    auto window=reinterpret_cast<HWND>(uint64_t(c.config[0])|(uint64_t(c.config[1])<<32));
    DWORD pid{};
    GetWindowThreadProcessId(window,&pid);
    if (!window || pid!=GetCurrentProcessId()) throw std::runtime_error("Invalid window");
    vsync=c.config[2]&1;
    deviceId=c.deviceId;
    generation=c.generation;
    count=c.slots;
    LUID target;
    std::memcpy(&target,c.luid,sizeof(target));
    checked(CreateDXGIFactory2(0,IID_PPV_ARGS(factory.put())));
    com_ptr<IDXGIAdapter1> adapter;
    checked(factory->EnumAdapterByLuid(target,IID_PPV_ARGS(adapter.put())));
    checked(D3D12CreateDevice(adapter.get(),D3D_FEATURE_LEVEL_12_0,IID_PPV_ARGS(device.put())));
    auto actual=device->GetAdapterLuid();
    if (std::memcmp(&actual,&target,8) || device->GetNodeCount()!=1)
        throw std::runtime_error("Different presentation adapter");
    D3D12_COMMAND_QUEUE_DESC q{};
    q.Type=D3D12_COMMAND_LIST_TYPE_DIRECT;
    q.NodeMask=1;
    checked(device->CreateCommandQueue(&q,IID_PPV_ARGS(queue.put())));
    auto fence=[&](auto& object,Shared& token) {
        checked(device->CreateFence(0,D3D12_FENCE_FLAG_SHARED,IID_PPV_ARGS(object.put())));
        checked(device->CreateSharedHandle(object.get(),nullptr,GENERIC_ALL,nullptr,&token.name));
    };
    fence(ready,start);
    fence(done,finish);
    out.sharedBytes=0;
    for (uint32_t n=0;n<count;n++) {
        auto& s=slots[n];
        checked(device->CreateCommandAllocator(q.Type,IID_PPV_ARGS(s.allocator.put())));
        checked(device->CreateCommandList(1,q.Type,s.allocator.get(),nullptr,IID_PPV_ARGS(s.commands.put())));
        checked(s.commands->Close());
        for (unsigned i=0;i<ports;i++) {
            unsigned id=c.portResources[i];
            auto& r=c.resources[id];
            D3D12_RESOURCE_DESC desc{};
            desc.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;
            desc.Width=r.width;
            desc.Height=r.height;
            desc.DepthOrArraySize=desc.MipLevels=1;
            desc.Format=format(r.format);
            desc.SampleDesc.Count=1;
            if (r.imageUsage&VK_IMAGE_USAGE_STORAGE_BIT)
                desc.Flags|=D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
            if (r.imageUsage&VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT)
                desc.Flags|=D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
            auto size=device->GetResourceAllocationInfo(1,1,&desc).SizeInBytes;
            if (!size || size>(1ull<<30)) throw std::runtime_error("Invalid presentation allocation");
            D3D12_HEAP_PROPERTIES heap{D3D12_HEAP_TYPE_DEFAULT};
            heap.CreationNodeMask=heap.VisibleNodeMask=1;
            checked(device->CreateCommittedResource(&heap,D3D12_HEAP_FLAG_SHARED,&desc,
                D3D12_RESOURCE_STATE_COMMON,nullptr,IID_PPV_ARGS(s.image[i].put())));
            out.sharedBytes+=size;
            checked(device->CreateSharedHandle(s.image[i].get(),nullptr,GENERIC_ALL,nullptr,&s.handle[i].name));
            out.resources[n*ports+id]=s.handle[i].name;
        }
    }
    auto& color=c.resources[c.portResources[3]];
    bool hdr=color.format==VK_FORMAT_R16G16B16A16_SFLOAT;
    out.privateBytes=uint64_t(color.width)*color.height*3*4;
    if (hdr) out.privateBytes+=prepareHdr(color.width,color.height);
    initialize(window,color,hdr ? DXGI_FORMAT_R10G10B10A2_UNORM : format(color.format));
    out.deviceId=deviceId;
    out.generation=generation;
    out.count=count*ports;
    out.nodeMask=1;
    out.ready=start.name;
    out.returned=finish.name;
    std::memcpy(out.luid,&actual,8);
}
namespace {
int32_t create(const StudioSubmitCreate* c,StudioSubmitImports* out,void** dst) try {
    if (!c || !out || !dst || c->size<sizeof(*c) || out->size<sizeof(*out) || c->abi!=1 ||
        c->configWords!=3 || !c->config || c->nodeMask!=1 || !c->slots || c->slots>3 ||
        !c->resources || c->resourceCount!=ports || !c->portResources || c->portCount!=ports ||
        !c->views || c->viewCount!=1 || c->views[0].portCount!=ports || !c->views[0].ports ||
        !out->resources || out->count<c->slots*ports) return STUDIO_PASS_INCOMPATIBLE;
    const char* keys[]={"scene","depth","motion","color"};
    uint32_t seen=0;
    auto port=c->views[0].ports;
    for (unsigned i=0;i<ports;i++) {
        auto index=c->portResources[i];
        if (index>=ports || (seen&(1u<<index)) || c->resources[index].layers!=1 ||
            std::strcmp(port[i].name,keys[i]) || port[i].access!=(i==3 ? STUDIO_PASS_UPDATE : STUDIO_PASS_SAMPLE))
            return STUDIO_PASS_INCOMPATIBLE;
        seen|=1u<<index;
    }
    if (port[0].format!=port[3].format || port[1].format!=VK_FORMAT_R32_SFLOAT ||
        port[2].format!=VK_FORMAT_R16G16_SFLOAT || port[0].extent.width!=port[3].extent.width ||
        port[0].extent.height!=port[3].extent.height || port[1].extent.width!=port[2].extent.width ||
        port[1].extent.height!=port[2].extent.height) return STUDIO_PASS_INCOMPATIBLE;
    auto p=std::make_unique<Presenter>();
    p->open(*c,*out);
    *dst=p.release();
    return STUDIO_PASS_OK;
} catch (const std::exception& e) {
    std::fprintf(stderr,"Frame generation unavailable: %s\n",e.what());
    return STUDIO_PASS_INCOMPATIBLE;
}
void release(void* p) { if (p) static_cast<Presenter*>(p)->release(); }
int32_t submit(void* p,const StudioSubmitRequest* r,StudioSubmitReceipt* result) try {
    auto& owner=*static_cast<Presenter*>(p);
    result->state=STUDIO_NOT_QUEUED;
    if (!current || r->deviceId!=owner.deviceId || r->generation!=owner.generation ||
        r->slot>=owner.count || r->viewCount!=1 || r->returnValue<=owner.last ||
        r->coverage!=15 || owner.done->GetCompletedValue()<owner.slots[r->slot].last) return STUDIO_PASS_FAILED;
    owner.render(*r,*result);
    return STUDIO_PASS_OK;
} catch (const std::exception& e) {
    std::fprintf(stderr,"Frame generation submission failed: %s\n",e.what());
    return STUDIO_PASS_FAILED;
}
void commit(void* p,const StudioSubmitCommit* c) { static_cast<Presenter*>(p)->reset=!c->published; }
uint32_t quiet(void* p) {
    auto& ctx=*static_cast<Presenter*>(p);
    return FAILED(ctx.device->GetDeviceRemovedReason()) ||
           (!ctx.unknown && ctx.done->GetCompletedValue()>=ctx.last);
}
void destroy(void* ctx) { delete static_cast<Presenter*>(ctx); }
const StudioSubmitPassApi fg{sizeof(StudioSubmitPassApi),1,"frameGenerate",1,1,STUDIO_PASS_SINGLE,1,1,3,
    STUDIO_SUBMIT_D3D12_RESOURCE,STUDIO_SUBMIT_D3D12_FENCE,create,release,submit,commit,quiet,destroy};
}
}
extern "C" __declspec(dllexport) const StudioSubmitPassApi* studioSubmitPassByName(uint32_t abi,const char* name) {
    return abi==1 && name && std::strcmp(name,bridge::fg.name)==0 ? &bridge::fg : nullptr;
}
