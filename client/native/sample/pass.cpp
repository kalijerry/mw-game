// 独立、可移除的可信样例。只使用公开的录制接口。
#include <renderer/RenderPass.h>
#include "palette.hpp"
#include <array>
#include <cstring>
#include <memory>
#include <new>

namespace {
constexpr uint32_t slots = 3;
struct Palette {
    VkDevice device{};
    VkShaderModule shader{};
    VkDescriptorSetLayout layout{};
    VkPipelineLayout binding{};
    VkPipeline pipeline{};
    VkDescriptorPool pool{};
    VkDescriptorSet sets[slots]{};

    ~Palette() {
        vkDestroyDescriptorPool(device, pool, nullptr);
        vkDestroyPipeline(device, pipeline, nullptr);
        vkDestroyPipelineLayout(device, binding, nullptr);
        vkDestroyDescriptorSetLayout(device, layout, nullptr);
        vkDestroyShaderModule(device, shader, nullptr);
    }
    bool build() {
        VkShaderModuleCreateInfo module{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
        module.pCode = palette;
        module.codeSize = sizeof(palette);
        if (vkCreateShaderModule(device, &module, nullptr, &shader) != VK_SUCCESS) return false;
        VkDescriptorSetLayoutBinding port{0, VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1, VK_SHADER_STAGE_COMPUTE_BIT};
        VkDescriptorSetLayoutCreateInfo set{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO};
        set.bindingCount = 1;
        set.pBindings = &port;
        if (vkCreateDescriptorSetLayout(device, &set, nullptr, &layout) != VK_SUCCESS) return false;
        VkPipelineLayoutCreateInfo args{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO};
        args.setLayoutCount = 1;
        args.pSetLayouts = &layout;
        if (vkCreatePipelineLayout(device, &args, nullptr, &binding) != VK_SUCCESS) return false;
        VkComputePipelineCreateInfo pipe{VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO};
        pipe.stage.sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO;
        pipe.stage.stage = VK_SHADER_STAGE_COMPUTE_BIT;
        pipe.stage.module = shader;
        pipe.stage.pName = "tint";
        pipe.layout = binding;
        if (vkCreateComputePipelines(device, {}, 1, &pipe, nullptr, &pipeline) != VK_SUCCESS) return false;
        VkDescriptorPoolSize size{VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, slots};
        VkDescriptorPoolCreateInfo storage{VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO};
        storage.poolSizeCount = 1;
        storage.pPoolSizes = &size;
        storage.maxSets = slots;
        if (vkCreateDescriptorPool(device, &storage, nullptr, &pool) != VK_SUCCESS) return false;
        std::array<VkDescriptorSetLayout, slots> layouts;
        layouts.fill(layout);
        VkDescriptorSetAllocateInfo allocate{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO};
        allocate.descriptorPool = pool;
        allocate.descriptorSetCount = slots;
        allocate.pSetLayouts = layouts.data();
        return vkAllocateDescriptorSets(device, &allocate, sets) == VK_SUCCESS;
    }
};

bool valid(const StudioRenderView& view) {
    if (view.size < sizeof(view) || view.portCount != 1 || !view.ports) return false;
    auto& p = view.ports[0];
    return p.size >= sizeof(p) && p.access == STUDIO_PASS_WRITE && p.name &&
        std::strcmp(p.name, "palette") == 0 && p.bytes == 16 &&
        (p.bufferUsage & VK_BUFFER_USAGE_STORAGE_BUFFER_BIT);
}

int32_t create(const StudioRenderCreate* c, void** out) noexcept {
    if (!c || c->size < sizeof(*c) || c->abi != STUDIO_RENDER_PASS_ABI || !c->device ||
        !out || c->configWords || !c->slots || c->slots > slots || c->viewCount != 1 ||
        !c->views || !valid(c->views[0]))
        return STUDIO_PASS_INCOMPATIBLE;
    auto p = std::unique_ptr<Palette>(new(std::nothrow) Palette{c->device});
    if (!p || !p->build()) return STUDIO_PASS_FAILED;
    *out = p.release();
    return STUDIO_PASS_OK;
}

int32_t record(void* ptr, const StudioRenderRecord* r) noexcept {
    if (!ptr || !r || r->size < sizeof(*r) || r->viewCount != 1 || r->slot >= slots ||
        !r->commands || !r->views || !valid(r->views[0]) || !r->views[0].ports[0].buffer) return STUDIO_PASS_INCOMPATIBLE;
    auto& p = *static_cast<Palette*>(ptr);
    const auto& port = r->views[0].ports[0];
    auto set = p.sets[r->slot];
    VkDescriptorBufferInfo target{port.buffer, port.offset, port.bytes};
    VkWriteDescriptorSet write{VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET};
    write.dstSet = set;
    write.descriptorCount = 1;
    write.descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_BUFFER;
    write.pBufferInfo = &target;
    vkUpdateDescriptorSets(p.device, 1, &write, 0, nullptr);
    vkCmdBindPipeline(r->commands, VK_PIPELINE_BIND_POINT_COMPUTE, p.pipeline);
    vkCmdBindDescriptorSets(r->commands, VK_PIPELINE_BIND_POINT_COMPUTE, p.binding, 0, 1, &set, 0, nullptr);
    vkCmdDispatch(r->commands, 1, 1, 1);
    if (r->commandsRecorded) r->commandsRecorded->dispatches = 1;
    return STUDIO_PASS_OK;
}
void commit(void*, const StudioRenderCommit*) noexcept {}
void destroy(void* ptr) noexcept { delete static_cast<Palette*>(ptr); }
}
extern "C" __declspec(dllexport) const StudioRenderPassApi* studioRenderPass(uint32_t abi) {
    static const StudioRenderPassApi api{sizeof(StudioRenderPassApi), STUDIO_RENDER_PASS_ABI,
        "palette", 1, 1, STUDIO_PASS_INDEPENDENT, 1, 0, slots, 0, 0, create, record, commit, destroy};
    return abi == api.abi ? &api : nullptr;
}
