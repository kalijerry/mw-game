// 代理交换链接管唯一的窗口呈现。只有 Present 完成对共享输入的使用后才归还所有权。
#include "interop.hpp"
#include <algorithm>
#include <tuple>
#include <chrono>

namespace bridge {
namespace {
using Clock=std::chrono::steady_clock;
thread_local std::weak_ptr<Output> prior;
float milliseconds(Clock::time_point since) {
    return std::chrono::duration<float,std::milli>(Clock::now()-since).count();
}
}
// 此时游戏状态已经交付。标记仅覆盖宿主准备、图提交和真实呈现，不代表输入到显示器的延迟。
void pace(LightingFrame* frame,LightingStage stage) {
    auto p=prior.lock();
    if (!p || p->window!=reinterpret_cast<HWND>(frame->window)) return;
    if (!frame->id) {
        frame->id=++p->id;
        auto t=Clock::now();
        result(LL(xellSleep)(p->latency,p->id),"latency pacing");
        frame->pacingMs=milliseconds(t);
        p->mark(p->latency,p->id,XELL_SIMULATION_START);
    }
    if (stage==LightingStage::Record) {
        p->mark(p->latency,p->id,XELL_SIMULATION_END);
        p->mark(p->latency,p->id,XELL_RENDERSUBMIT_START);
    }
}
Output::~Output() {
    swap=nullptr;
    if (generator) destroyFG(generator);
    if (latency) destroyLL(latency);
}
void Presenter::initialize(HWND window,const StudioSubmitResource& color,DXGI_FORMAT format) {
    if (auto old=prior.lock(); old && old->window==window && old->width==color.width &&
        old->height==color.height && old->format==format) {
        com_ptr<ID3D12Device> parent;
        checked(old->queue->GetDevice(IID_PPV_ARGS(parent.put())));
        if (parent.get()!=device.get()) throw std::runtime_error("Presentation device changed");
        output=old;
        queue=old->queue;
        return;
    }
    output=std::make_shared<Output>();
    output->window=window;
    output->width=color.width;
    output->height=color.height;
    output->format=format;
    output->queue=queue;
    auto [swap,latency,generator]=std::tie(output->swap,output->latency,output->generator);
    result(LL(xellD3D12CreateContext)(device.get(),&latency),"latency context");
    xell_sleep_params_t sleep{};
    sleep.bLowLatencyMode=1;
    result(LL(xellSetSleepMode)(latency,&sleep),"latency mode");
    result(FG(xefgSwapChainD3D12CreateContext)(device.get(),&generator),"context");
    result(FG(xefgSwapChainSetLatencyReduction)(generator,latency),"latency setup");
    xefg_swapchain_d3d12_init_params_t init{};
    init.maxInterpolatedFrames=1;
    init.uiMode=XEFG_SWAPCHAIN_UI_MODE_BACKBUFFER_HUDLESS;
    init.creationNodeMask=init.visibleNodeMask=1;
    DXGI_SWAP_CHAIN_DESC1 desc{};
    desc.Width=color.width;
    desc.Height=color.height;
    desc.Format=format;
    desc.BufferCount=3;
    desc.SampleDesc.Count=1;
    desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.SwapEffect=DXGI_SWAP_EFFECT_FLIP_DISCARD;
    desc.AlphaMode=DXGI_ALPHA_MODE_IGNORE;
    result(FG(xefgSwapChainD3D12InitFromSwapChainDesc)(generator,window,&desc,nullptr,queue.get(),
        factory.get(),&init),"window");
    result(FG(xefgSwapChainD3D12GetSwapChainPtr)(generator,IID_PPV_ARGS(swap.put())),"swap chain");
    if (format==DXGI_FORMAT_R10G10B10A2_UNORM) {
        UINT support{};
        auto space=DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
        checked(swap->CheckColorSpaceSupport(space,&support));
        if (!(support&DXGI_SWAP_CHAIN_COLOR_SPACE_SUPPORT_FLAG_PRESENT))
            throw std::runtime_error("HDR10 presentation not available");
        checked(swap->SetColorSpace1(space));
    }
    result(FG(xefgSwapChainSetEnabled)(generator,1),"enable");
    output->enabled=true;
    prior=output;
    std::fprintf(stderr,"Frame generation ready %ux%u\n",color.width,color.height);
}

void change(ID3D12GraphicsCommandList* cmd,ID3D12Resource* resource,D3D12_RESOURCE_STATES from,
            D3D12_RESOURCE_STATES to) {
    D3D12_RESOURCE_BARRIER b{};
    b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    b.Transition={resource,D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,from,to};
    cmd->ResourceBarrier(1,&b);
}
void Presenter::render(const StudioSubmitRequest& r,StudioSubmitReceipt& receipt) {
    auto& s=slots[r.slot];
    auto& present=*output;
    auto& swap=present.swap;
    auto latency=present.latency;
    auto generator=present.generator;
    auto mark=present.mark;
    auto& enabled=present.enabled;
    auto& f=*current;
    auto id=f.id;
    auto start=Clock::now();
    if (!id || id!=present.id) throw std::runtime_error("Missing frame markers");
    checked(s.allocator->Reset());
    auto cmd=s.commands.get();
    checked(cmd->Reset(s.allocator.get(),nullptr));
    com_ptr<ID3D12Resource> target;
    checked(swap->GetBuffer(swap->GetCurrentBackBufferIndex(),IID_PPV_ARGS(target.put())));
    auto color=s.image[3].get();
    auto size=color->GetDesc();
    if (conversion) outputHdr(r.slot,target.get());
    else {
        change(cmd,color,D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_COPY_SOURCE);
        change(cmd,target.get(),D3D12_RESOURCE_STATE_PRESENT,D3D12_RESOURCE_STATE_COPY_DEST);
        cmd->CopyResource(target.get(),color);
        change(cmd,target.get(),D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_PRESENT);
        change(cmd,color,D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_COMMON);
    }

    if (enabled!=bool(f.enabled)) {
        result(FG(xefgSwapChainSetEnabled)(generator,f.enabled),"switch");
        enabled=f.enabled!=0;
        reset=true;
    }
    if (enabled) {
        constexpr xefg_swapchain_resource_type_t kinds[]={XEFG_SWAPCHAIN_RES_HUDLESS_COLOR,
            XEFG_SWAPCHAIN_RES_DEPTH,XEFG_SWAPCHAIN_RES_MOTION_VECTOR};
        for (uint32_t i=0;i<3;i++) {
            auto resource=conversion && !i ? s.wide.get() : s.image[i].get();
            auto desc=resource->GetDesc();
            xefg_swapchain_d3d12_resource_data_t data{};
            data.type=kinds[i];
            data.validity=XEFG_SWAPCHAIN_RV_UNTIL_NEXT_PRESENT;
            data.resourceSize={uint32_t(desc.Width),desc.Height};
            data.pResource=resource;
            data.incomingState=D3D12_RESOURCE_STATE_COMMON;
            result(FG(xefgSwapChainD3D12TagFrameResource)(generator,nullptr,id,&data),"tag texture");
        }
        xefg_swapchain_frame_constant_data_t constants{};
        std::memcpy(constants.viewMatrix,f.view,sizeof(f.view));
        std::memcpy(constants.projectionMatrix,f.projection,sizeof(f.projection));
        constants.jitterOffsetX=f.x;
        constants.jitterOffsetY=f.y;
        constants.motionVectorScaleX=constants.motionVectorScaleY=1.f;
        constants.resetHistory=f.reset || reset || r.views[0].reset;
        constants.frameRenderTime=f.milliseconds;
        result(FG(xefgSwapChainTagFrameConstants)(generator,id,&constants),"tag camera");
        result(FG(xefgSwapChainSetPresentId)(generator,id),"identifier");
    }
    checked(cmd->Close());
    checked(queue->Wait(ready.get(),r.readyValue));
    receipt.state=STUDIO_QUEUE_UNKNOWN;
    unknown=true;
    ID3D12CommandList* lists[]={cmd};
    queue->ExecuteCommandLists(1,lists);
    mark(latency,id,XELL_RENDERSUBMIT_END);
    f.submitMs=milliseconds(start);
    start=Clock::now();
    mark(latency,id,XELL_PRESENT_START);
    auto hr=swap->Present(vsync,0);
    mark(latency,id,XELL_PRESENT_END);
    f.presentMs=milliseconds(start);
    checked(queue->Signal(done.get(),r.returnValue));
    unknown=false;
    s.last=last=r.returnValue;
    receipt.slot=r.slot;
    receipt.deviceId=r.deviceId;
    receipt.generation=r.generation;
    receipt.coverage=r.coverage;
    receipt.value=last;
    receipt.state=STUDIO_QUEUED;
    receipt.commands.barriers=conversion ? 8 : 4;
    receipt.commands.copyBytes=conversion ? 0 : size.Width*size.Height*4;
    checked(hr);
    if (!enabled) {
        // 切镜头或暂停时 SDK 可能仍返回上一次插帧的计数。
        f.result=0;
        f.presented=hr==S_OK ? 1u : 0u;
        f.generated=0;
        return;
    }
    xefg_swapchain_present_status_t status{};
    auto rc=FG(xefgSwapChainGetLastPresentStatus)(generator,&status);
    f.result=rc==0 ? status.frameGenResult : rc;
    f.presented=rc==0 ? status.framesPresented : 0;
    f.generated=rc==0 && status.isFrameGenEnabled && status.frameGenResult==0 &&
                status.framesPresented>1 ? status.framesPresented-1 : 0;
}
}
