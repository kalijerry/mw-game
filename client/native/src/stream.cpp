#include "host.hpp"
#include <algorithm>
#include <bit>
#include <cstring>

namespace desktop {
namespace {
constexpr VkBufferUsageFlags usage = VK_BUFFER_USAGE_STORAGE_BUFFER_BIT |
    VK_BUFFER_USAGE_TRANSFER_DST_BIT | VK_BUFFER_USAGE_TRANSFER_SRC_BIT;
uint32_t capacity(Device& d, uint64_t n, uint32_t base, bool fixed = false) {
    uint64_t limit = std::min<uint64_t>(d.props.limits.maxStorageBufferRange, d.maxBufferSize) & ~3ull;
    ensure(n <= limit, "Native resource exceeds the device's storage range");
    // 图块只做整包替换，没有网格池的增长需求。按兆字节对齐，避免预留近一倍的空间。
    uint64_t bytes = std::max(n, uint64_t(base));
    uint64_t target = fixed ? ((bytes + 0xfffff) & ~0xfffffull) : std::bit_ceil(bytes);
    return uint32_t(std::min(limit, target));
}
void barrier(VkCommandBuffer cmd, VkPipelineStageFlags2 src, VkAccessFlags2 access) {
    VkMemoryBarrier2 b{VK_STRUCTURE_TYPE_MEMORY_BARRIER_2};
    b.srcStageMask = src;
    b.srcAccessMask = access;
    b.dstStageMask = VK_PIPELINE_STAGE_2_COPY_BIT;
    b.dstAccessMask = VK_ACCESS_2_TRANSFER_READ_BIT | VK_ACCESS_2_TRANSFER_WRITE_BIT;
    VkDependencyInfo info{VK_STRUCTURE_TYPE_DEPENDENCY_INFO};
    info.memoryBarrierCount = 1;
    info.pMemoryBarriers = &b;
    vkCmdPipelineBarrier2(cmd, &info);
}
}

Flight::~Flight() {
    if (buildClock) vkDestroyQueryPool(dev.dev,buildClock,nullptr);
    if (pool) vkDestroyCommandPool(dev.dev, pool, nullptr);
}
void Flight::reset(bool ray) {
    retired.clear();
    if (pool) {
        check(vkResetCommandPool(dev.dev, pool, 0), "Reset transfer commands");
        return;
    }
    VkCommandPoolCreateInfo ci{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO};
    ci.queueFamilyIndex = dev.family;
    ci.flags = VK_COMMAND_POOL_CREATE_TRANSIENT_BIT;
    check(vkCreateCommandPool(dev.dev, &ci, nullptr, &pool), "Create transfer pool");
    VkCommandBufferAllocateInfo info{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO};
    info.commandPool = pool;
    info.commandBufferCount = ray ? 4 : 2;
    info.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY;
    VkCommandBuffer buffers[4]{};
    check(vkAllocateCommandBuffers(dev.dev, &info, buffers), "Create transfer commands");
    transfer = buffers[0];
    output = buffers[1];
    build = buffers[2];
    parts = buffers[3];
}

// 单队列里用屏障保护重用范围。增长时留住旧分配直到拷贝完成，已有静态数据只在设备内搬移。
uint64_t Stream::update(Flight& slot, const MwDelta& delta, const Views* mask) {
    ensure(delta.world > world || (delta.world == world && delta.sequence >= sequence), "Old scene delta");
    const auto changes = items<MwPatch>(delta.patches);
    if (changes.empty() && !mask && memory[0]) {
        if (query && world!=delta.world) track(delta);
        world = delta.world;
        sequence = delta.sequence;
        return 0;
    }
    uint64_t sizes[5]{}, total{};
    std::array<std::vector<VkBufferCopy>, 5> regions;
    for (auto& w : changes) {
        ensure(w.pool < MW_COVERAGE && w.source.data && w.source.bytes &&
               w.source.bytes <= UINT32_MAX && (w.offset | w.source.bytes) % 4 == 0,
               "Invalid upload span");
        sizes[w.pool] = std::max(sizes[w.pool], w.offset + w.source.bytes);
        regions[w.pool].push_back({total, w.offset, w.source.bytes});
        total += w.source.bytes;
    }
    if (mask) {
        sizes[MW_COVERAGE] = mask->words.size() * 4;
        regions[MW_COVERAGE].push_back({total, 0, sizes[MW_COVERAGE]});
        total += sizes[MW_COVERAGE];
    }
    ensure(total <= UINT32_MAX && total <= dev.maxBufferSize, "Upload batch is too large");
    // 拒绝整批时，旧分配和在途引用必须保持原样。
    for (auto& ranges : regions) {
        std::ranges::sort(ranges, {}, &VkBufferCopy::dstOffset);
        for (size_t j = 1; j < ranges.size(); ++j)
            ensure(ranges[j-1].dstOffset + ranges[j-1].size <= ranges[j].dstOffset, "Overlapping scene writes");
    }
    for (auto bytes : sizes)
        ensure(bytes <= dev.maxBufferSize && bytes <= dev.props.limits.maxStorageBufferRange,
               "Scene range exceeds storage limit");
    if (slot.staging.bytes < total) slot.staging = dev.staging(std::max(total, uint64_t(1<<18)));
    auto cmd = slot.transfer;
    VkCommandBufferBeginInfo start{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
    start.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
    check(vkBeginCommandBuffer(cmd, &start), "Begin scene upload");
    barrier(cmd, VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, VK_ACCESS_2_MEMORY_READ_BIT | VK_ACCESS_2_MEMORY_WRITE_BIT);
    bool moved = false;
    for (uint32_t i = 0; i < memory.size(); ++i) {
        auto& current = memory[i];
        if (current && current->bytes >= sizes[i]) continue;
        const auto flags = usage | (query && i < MW_TILES ? gpu::bufferUsage(gpu::Use::BuildInput) : 0u) | (i == MW_INDICES ? VK_BUFFER_USAGE_INDEX_BUFFER_BIT : 0u);
        auto buffer = std::make_shared<Buffer>(dev.buffer(capacity(dev, sizes[i], minimum[i], i == MW_TILES), flags));
        if (current && (i < MW_TILES || i == MW_ATLAS)) {
            VkBufferCopy copy{0, 0, current->bytes};
            vkCmdCopyBuffer(cmd, current->handle, buffer->handle, 1, &copy);
            moved = true;
        }
        if (current) slot.retired.push_back(std::move(current));
        current = std::move(buffer);
    }
    if (moved) barrier(cmd, VK_PIPELINE_STAGE_2_COPY_BIT, VK_ACCESS_2_TRANSFER_WRITE_BIT);
    uint64_t offset = 0;
    auto append = [&](const void* source, uint64_t n) {
        std::memcpy(static_cast<uint8_t*>(slot.staging.mapped) + offset, source, n);
        offset += n;
    };
    for (auto& w : changes) append(w.source.data, w.source.bytes);
    if (mask) append(mask->words.data(), sizes[MW_COVERAGE]);
    if (total) check(vmaFlushAllocation(dev.allocator, slot.staging.allocation, 0, total), "Flush scene upload");
    for (uint32_t i = 0; i < regions.size(); ++i) {
        auto& ranges = regions[i];
        if (ranges.empty()) continue;
        vkCmdCopyBuffer(cmd, slot.staging.handle, memory[i]->handle, uint32_t(ranges.size()), ranges.data());
    }
    check(vkEndCommandBuffer(cmd), "End scene upload");
    check(dev.submit({"desktop-scene", cmd}, slot.last), "Submit scene upload");
    for (uint32_t i = 0; i < memory.size(); ++i) {
        if (sizes[i] || !versions[i]) {
            writes[i] = slot.last;
            ++versions[i];
        }
    }
    if (query) track(delta);
    world = delta.world;
    sequence = delta.sequence;
    return total;
}

void Stream::local(Flight& slot, const MwFrame& f) {
    const MwSpan spans[] = {{&f.view, sizeof(f.view)}, f.objects, f.hand, f.ui, f.lamps};
    for (size_t i = advanced ? 1 : 0; i < slot.local.size(); ++i) {
        auto& buffer = slot.local[i];
        const auto span = spans[i];
        auto size = localSize[i] = capacity(dev, span.bytes, localSize[i]);
        const bool fresh = !buffer || buffer->bytes < size;
        if (fresh) buffer = std::make_shared<Buffer>(dev.buffer(size, VK_BUFFER_USAGE_STORAGE_BUFFER_BIT, true));
        const auto bytes = items<std::byte>(span);
        size_t first = 0;
        if (i == 1 || i == 4) {
            auto& last = slot.cached[i == 1 ? 0 : 1];
            if (fresh) last.clear();
            // 常驻区块排在活动实体之前。只写本槽与新表差异开始的位置以后的内容。
            size_t shared = std::min(last.size(), bytes.size());
            if (shared && !std::memcmp(last.data(), bytes.data(), shared)) first = shared;
            else if (shared && i == 1) {
                for (size_t n : {size_t(80 * 64), size_t(80)})
                    while (first + n <= shared &&
                           !std::memcmp(last.data()+first, bytes.data()+first, n)) first += n;
            }
            if (first == bytes.size()) continue;
            last.resize(bytes.size());
            std::memcpy(last.data()+first, bytes.data()+first, bytes.size()-first);
        }
        if (first == bytes.size()) continue;
        buffer->write(bytes.data()+first, bytes.size()-first, first);
        slot.bytes += bytes.size()-first;
    }
}
}
