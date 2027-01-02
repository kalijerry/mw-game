#pragma once
#define MW_RECONSTRUCT_EXPORT
#include "shared.hpp"
#include "SubmitPass.h"
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_6.h>
#include <winrt/base.h>
#include <xell/xell_d3d12.h>
#include <xess_fg/xefg_swapchain_d3d12.h>
#include <cstdio>
#include <cstring>
#include <memory>
#include <stdexcept>

namespace bridge {
using winrt::com_ptr;
inline void checked(HRESULT hr) {
    if (FAILED(hr)) {
        std::fprintf(stderr,"Presentation HRESULT %08lx\n",hr);
        throw std::runtime_error("D3D12 interop");
    }
}
inline void result(int code,const char* site) {
    if (code<0) {
        std::fprintf(stderr,"Presentation %s failed (%d)\n",site,code);
        throw std::runtime_error(site);
    }
}
template<class T> T lookup(const wchar_t* file,const char* symbol) {
    auto h=GetModuleHandleW(file);
    auto f=h ? GetProcAddress(h,symbol) : nullptr;
    if (!f) throw std::runtime_error(symbol);
    return reinterpret_cast<T>(f);
}
#define FG(name) lookup<decltype(&name)>(L"libxess_fg.dll",#name)
#define LL(name) lookup<decltype(&name)>(L"libxell.dll",#name)
struct Shared {
    HANDLE name{};
    void release() { if (name) CloseHandle(name); name=nullptr; }
    ~Shared() { release(); }
};
constexpr unsigned ports=4;
struct Slot {
    com_ptr<ID3D12CommandAllocator> allocator;
    com_ptr<ID3D12GraphicsCommandList> commands;
    com_ptr<ID3D12Resource> image[ports], wide;
    Shared handle[ports];
    uint64_t last{};
};

void change(ID3D12GraphicsCommandList*,ID3D12Resource*,D3D12_RESOURCE_STATES,D3D12_RESOURCE_STATES);
// 一个窗口只能有一条代理交换链。切换着色器和查询变体时沿用已初始化的呈现队列，
// 新计划各自保留共享资源与时间线，候选计划失败不会破坏当前呈现。
struct Output {
    com_ptr<ID3D12CommandQueue> queue;
    HWND window{};
    uint32_t width{},height{},id{};
    DXGI_FORMAT format{};
    bool enabled{};
    com_ptr<IDXGISwapChain4> swap;
    xell_context_handle_t latency{};
    xefg_swapchain_handle_t generator{};
    decltype(&xefgSwapChainDestroy) destroyFG=FG(xefgSwapChainDestroy);
    decltype(&xellDestroyContext) destroyLL=LL(xellDestroyContext);
    decltype(&xellAddMarkerData) mark=LL(xellAddMarkerData);
    ~Output();
};
struct Presenter {
    com_ptr<ID3D12RootSignature> root;
    com_ptr<ID3D12PipelineState> conversion;
    com_ptr<ID3D12DescriptorHeap> inputs, outputs;
    uint32_t resourceStride{}, targetStride{};
    uint64_t prepareHdr(uint32_t,uint32_t);
    void outputHdr(uint32_t,ID3D12Resource*);
    com_ptr<IDXGIFactory4> factory;
    com_ptr<ID3D12Device> device;
    com_ptr<ID3D12CommandQueue> queue;
    com_ptr<ID3D12Fence> ready,done;
    Shared start,finish;
    Slot slots[3];
    std::shared_ptr<Output> output;
    uint64_t deviceId{},generation{},last{};
    uint32_t count{},vsync{};
    bool reset=true,unknown{};
    void open(const StudioSubmitCreate&,StudioSubmitImports&);
    void release();
    void initialize(HWND,const StudioSubmitResource&,DXGI_FORMAT);
    void render(const StudioSubmitRequest&,StudioSubmitReceipt&);
};
}
