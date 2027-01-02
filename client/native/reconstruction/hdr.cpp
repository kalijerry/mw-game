// 在呈现队列做一次双目标绘制。颜色输入仍由同一对跨 API 时间线保护。
#include "interop.hpp"
#include "hdr.inc"

namespace bridge {
uint64_t Presenter::prepareHdr(uint32_t width,uint32_t height) {
    D3D12_DESCRIPTOR_HEAP_DESC heap{};
    heap.NumDescriptors=2*count;
    heap.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
    heap.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
    checked(device->CreateDescriptorHeap(&heap,IID_PPV_ARGS(inputs.put())));
    resourceStride=device->GetDescriptorHandleIncrementSize(heap.Type);
    heap.Type=D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
    heap.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
    checked(device->CreateDescriptorHeap(&heap,IID_PPV_ARGS(outputs.put())));
    targetStride=device->GetDescriptorHandleIncrementSize(heap.Type);

    D3D12_DESCRIPTOR_RANGE range{D3D12_DESCRIPTOR_RANGE_TYPE_SRV,2,0,0,0};
    D3D12_ROOT_PARAMETER param{};
    param.ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
    param.DescriptorTable={1,&range};
    param.ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
    D3D12_ROOT_SIGNATURE_DESC signature{1,&param};
    com_ptr<ID3DBlob> blob;
    checked(D3D12SerializeRootSignature(&signature,D3D_ROOT_SIGNATURE_VERSION_1,blob.put(),nullptr));
    checked(device->CreateRootSignature(1,blob->GetBufferPointer(),blob->GetBufferSize(),IID_PPV_ARGS(root.put())));

    constexpr auto format=DXGI_FORMAT_R10G10B10A2_UNORM;
    D3D12_GRAPHICS_PIPELINE_STATE_DESC p{};
    p.pRootSignature=root.get();
    p.VS={cover,sizeof(cover)};
    p.PS={encode,sizeof(encode)};
    p.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
    p.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
    p.RasterizerState.DepthClipEnable=true;
    auto& blend=p.BlendState.RenderTarget[0];
    blend.RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
    blend.SrcBlend=blend.SrcBlendAlpha=D3D12_BLEND_ONE;
    blend.DestBlend=blend.DestBlendAlpha=D3D12_BLEND_ZERO;
    blend.BlendOp=blend.BlendOpAlpha=D3D12_BLEND_OP_ADD;
    blend.LogicOp=D3D12_LOGIC_OP_NOOP;
    p.SampleDesc.Count=1;
    p.SampleMask=~0u;
    p.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
    p.NumRenderTargets=2;
    p.RTVFormats[0]=p.RTVFormats[1]=format;
    p.NodeMask=1;
    checked(device->CreateGraphicsPipelineState(&p,IID_PPV_ARGS(conversion.put())));

    D3D12_HEAP_PROPERTIES local{D3D12_HEAP_TYPE_DEFAULT};
    local.CreationNodeMask=local.VisibleNodeMask=1;
    D3D12_RESOURCE_DESC desc{};
    desc.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    desc.Width=width;
    desc.Height=height;
    desc.DepthOrArraySize=desc.MipLevels=1;
    desc.Format=format;
    desc.SampleDesc.Count=1;
    desc.Flags=D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    auto srv=inputs->GetCPUDescriptorHandleForHeapStart();
    auto rtv=outputs->GetCPUDescriptorHandleForHeapStart();
    for (uint32_t i=0;i<count;i++) {
        auto& s=slots[i];
        checked(device->CreateCommittedResource(&local,D3D12_HEAP_FLAG_NONE,&desc,
            D3D12_RESOURCE_STATE_COMMON,nullptr,IID_PPV_ARGS(s.wide.put())));
        device->CreateRenderTargetView(s.wide.get(),nullptr,rtv);
        rtv.ptr+=2*targetStride;
        for (uint32_t n : {0u,3u}) {
            device->CreateShaderResourceView(s.image[n].get(),nullptr,srv);
            srv.ptr+=resourceStride;
        }
    }
    return count*device->GetResourceAllocationInfo(1,1,&desc).SizeInBytes;
}

void Presenter::outputHdr(uint32_t slot,ID3D12Resource* target) {
    auto& s=slots[slot];
    auto cmd=s.commands.get();
    auto d=target->GetDesc();
    D3D12_VIEWPORT view{0,0,float(d.Width),float(d.Height),0,1};
    D3D12_RECT scissor{0,0,LONG(d.Width),LONG(d.Height)};
    auto srv=inputs->GetGPUDescriptorHandleForHeapStart();
    auto rtv=outputs->GetCPUDescriptorHandleForHeapStart();
    srv.ptr+=2*slot*resourceStride;
    rtv.ptr+=2*slot*targetStride;
    device->CreateRenderTargetView(target,nullptr,{rtv.ptr+targetStride});
    auto transition=[&](bool begin) {
        auto barrier=[&](ID3D12Resource* image,D3D12_RESOURCE_STATES state) {
            auto idle=D3D12_RESOURCE_STATE_COMMON; // PRESENT 与 COMMON 的值相同。
            change(cmd,image,begin ? idle : state,begin ? state : idle);
        };
        barrier(s.image[0].get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        barrier(s.image[3].get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        barrier(s.wide.get(),D3D12_RESOURCE_STATE_RENDER_TARGET);
        barrier(target,D3D12_RESOURCE_STATE_RENDER_TARGET);
    };
    transition(true);
    ID3D12DescriptorHeap* heaps[]={inputs.get()};
    cmd->SetPipelineState(conversion.get());
    cmd->SetGraphicsRootSignature(root.get());
    cmd->SetDescriptorHeaps(1,heaps);
    cmd->SetGraphicsRootDescriptorTable(0,srv);
    cmd->RSSetViewports(1,&view);
    cmd->RSSetScissorRects(1,&scissor);
    cmd->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    cmd->OMSetRenderTargets(2,&rtv,true,nullptr);
    cmd->DrawInstanced(3,1,0,0);
    transition(false);
}
}
