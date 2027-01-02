#include "host.hpp"
#include <algorithm>
#include <cstring>

namespace desktop {
namespace {
constexpr auto targetUsage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT;
VkSemaphore semaphore(Device& d) {
    VkSemaphore result{};
    VkSemaphoreCreateInfo info{VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO};
    check(vkCreateSemaphore(d.dev, &info, nullptr, &result), "Create display semaphore");
    return result;
}
}

void Display::init(const MwConfig& c,const std::filesystem::path& folder) {
    dual = c.flags & MW_DUAL;
    DeviceBootstrap boot;
    if (c.hwnd) {
        boot.instanceExtensions = {VK_KHR_SURFACE_EXTENSION_NAME, VK_KHR_WIN32_SURFACE_EXTENSION_NAME};
        if (wantHDR) {
            uint32_t n=0;
            check(vkEnumerateInstanceExtensionProperties(nullptr,&n,nullptr),"Query color spaces");
            std::vector<VkExtensionProperties> extensions(n);
            check(vkEnumerateInstanceExtensionProperties(nullptr,&n,extensions.data()),"Read color spaces");
            if (std::ranges::any_of(extensions,[](auto& e) {
                return !std::strcmp(e.extensionName,VK_EXT_SWAPCHAIN_COLOR_SPACE_EXTENSION_NAME);
            })) boot.instanceExtensions.push_back(VK_EXT_SWAPCHAIN_COLOR_SPACE_EXTENSION_NAME);
        }
        boot.surfaces.push_back({&surface, [window = HWND(c.hwnd)](VkInstance instance) {
            VkWin32SurfaceCreateInfoKHR info{VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR};
            info.hwnd = window;
            info.hinstance = GetModuleHandleW(nullptr);
            VkSurfaceKHR result{};
            check(vkCreateWin32SurfaceKHR(instance, &info, nullptr, &result), "Create window surface");
            return result;
        }});
    }
    boot.images.extendedStorage = advanced;
    device(boot,(c.flags & MW_VALIDATE)!=0,folder);
}

Display::~Display() {
    clear();
    if (surface) vkDestroySurfaceKHR(dev.instance, surface, nullptr);
}
void Display::clear() {
    images.clear();
    for (auto& image : targets) image.clear();
    for (auto sem : done) if (sem) vkDestroySemaphore(dev.dev, sem, nullptr);
    done.clear();
    for (auto& sem : available) if (sem) vkDestroySemaphore(dev.dev, std::exchange(sem, {}), nullptr);
    if (chain) vkDestroySwapchainKHR(dev.dev, std::exchange(chain, {}), nullptr);
}

void Display::resize(const MwConfig& c) {
    clear();
    size = {c.width, c.height};
    stale = false;
    if (!size.width || !size.height) return;
    hdr=wantHDR && !surface;
    format=hdr ? VK_FORMAT_R16G16B16A16_SFLOAT : VK_FORMAT_R8G8B8A8_UNORM;
    if (surface) {
        VkSurfaceCapabilitiesKHR caps{};
        check(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(dev.gpu, surface, &caps), "Query surface");
        if (caps.currentExtent.width != UINT32_MAX) size = caps.currentExtent;
        if (dual && size.width < 2) size.width = 0;
        if (!size.width || !size.height) return;
        uint32_t n{};
        check(vkGetPhysicalDeviceSurfaceFormatsKHR(dev.gpu, surface, &n, nullptr), "Query format count");
        std::vector<VkSurfaceFormatKHR> formats(n);
        check(vkGetPhysicalDeviceSurfaceFormatsKHR(dev.gpu, surface, &n, formats.data()), "Query formats");
        auto choice = std::ranges::find_if(formats, [](auto f) {
            return f.colorSpace == VK_COLOR_SPACE_SRGB_NONLINEAR_KHR &&
                (f.format == VK_FORMAT_B8G8R8A8_UNORM || f.format == VK_FORMAT_R8G8B8A8_UNORM);
        });
        if (wantHDR) {
            auto linear=std::ranges::find_if(formats,[](auto f) {
                return f.format==VK_FORMAT_R16G16B16A16_SFLOAT &&
                       f.colorSpace==VK_COLOR_SPACE_EXTENDED_SRGB_LINEAR_EXT;
            });
            if (linear!=formats.end()) { choice=linear; hdr=true; }
            else std::fprintf(stderr,"Linear HDR surface unavailable, using SDR\n");
        }
        ensure(choice != formats.end(), "Window has no compatible color format");
        format = choice->format;
        if (proxy) {
            if (!hdr) format=VK_FORMAT_R8G8B8A8_UNORM;
            for (auto& t : targets) t=dev.image(output(),format,targetUsage,1);
            return;
        }
        check(vkGetPhysicalDeviceSurfacePresentModesKHR(dev.gpu, surface, &n, nullptr), "Query display modes");
        std::vector<VkPresentModeKHR> modes(n);
        check(vkGetPhysicalDeviceSurfacePresentModesKHR(dev.gpu, surface, &n, modes.data()), "Query display modes");
        mode = VK_PRESENT_MODE_FIFO_KHR;
        if (!(c.flags & MW_VSYNC)) {
            for (auto m : {VK_PRESENT_MODE_MAILBOX_KHR, VK_PRESENT_MODE_IMMEDIATE_KHR})
                if (std::ranges::find(modes, m) != modes.end()) { mode = m; break; }
        }
        VkSwapchainCreateInfoKHR info{VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR};
        info.surface = surface;
        info.minImageCount = std::max(Frames, caps.minImageCount);
        if (caps.maxImageCount) info.minImageCount = std::min(info.minImageCount, caps.maxImageCount);
        info.imageFormat = format;
        info.imageColorSpace = choice->colorSpace;
        info.imageExtent = size;
        info.imageArrayLayers = 1;
        info.imageUsage = blit() ? VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT : targetUsage;
        ensure((caps.supportedUsageFlags & info.imageUsage) == info.imageUsage, "Incompatible surface usage");
        info.imageSharingMode = VK_SHARING_MODE_EXCLUSIVE;
        info.preTransform = caps.currentTransform;
        info.compositeAlpha = VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR;
        info.presentMode = mode;
        info.clipped = true;
        check(vkCreateSwapchainKHR(dev.dev, &info, nullptr, &chain), "Create swapchain");
        check(vkGetSwapchainImagesKHR(dev.dev, chain, &n, nullptr), "Query image count");
        std::vector<VkImage> handles(n);
        check(vkGetSwapchainImagesKHR(dev.dev, chain, &n, handles.data()), "Query images");
        done.reserve(n);
        for (auto h : handles) {
            images.push_back(dev.external(h, size, format, 1, info.imageUsage));
            done.push_back(semaphore(dev));
        }
        for (auto& sem : available) sem = semaphore(dev);
    }
    if (!surface || blit()) {
        auto extent=output();
        if (dual) extent.width=std::max(1u,extent.width/2);
        for (auto& t : targets) t = dev.image(extent, format, targetUsage, dual ? 2 : 1);
    }
}

bool Display::acquire(uint32_t slot) {
    if (!size.width || !size.height || stale) return false;
    if (!chain) return true;
    auto r = vkAcquireNextImageKHR(dev.dev, chain, 3000000000ull, available[slot], {}, &current);
    if (r == VK_ERROR_OUT_OF_DATE_KHR) { stale = true; return false; }
    if (r == VK_SUBOPTIMAL_KHR) stale = true;
    else check(r, "Acquire swapchain image");
    return true;
}
Destination Display::destination(uint32_t slot, bool capture) {
    if (!chain || blit()) {
        return {&targets[slot], (capture || chain) ? VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL
                                                 : VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL};
    }
    Destination dst{&images[current], capture ? VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL :
        VK_IMAGE_LAYOUT_PRESENT_SRC_KHR, available[slot], capture ? VkSemaphore{} : done[current]};
    dst.waitStages = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT;
    dst.synchronizedReuse = true;
    return dst;
}
void Display::present() {
    if (!chain) return;
    VkPresentInfoKHR info{VK_STRUCTURE_TYPE_PRESENT_INFO_KHR};
    info.waitSemaphoreCount = info.swapchainCount = 1;
    info.pWaitSemaphores = &done[current];
    info.pSwapchains = &chain;
    info.pImageIndices = &current;
    std::lock_guard lock(dev.queueMutex);
    auto r = vkQueuePresentKHR(dev.queue, &info);
    if (r == VK_ERROR_OUT_OF_DATE_KHR || r == VK_SUBOPTIMAL_KHR) stale = true;
    else check(r, "Queue presentation");
}

Point Display::finish(uint32_t slot, VkCommandBuffer cmd, Buffer* copy) {
    if (!copy && !(chain && blit())) return dev.submittedPoint();
    auto& source = chain && !blit() ? images[current] : targets[slot];
    VkCommandBufferBeginInfo start{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
    start.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
    check(vkBeginCommandBuffer(cmd, &start), "Begin output copy");
    if (copy) {
        auto e = source.extent;
        *copy = dev.buffer((hdr ? 8ull : 4ull) * e.width * e.height * source.layers, VK_BUFFER_USAGE_TRANSFER_DST_BIT, true, true);
        VkBufferImageCopy region{};
        region.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, source.layers};
        region.imageExtent = {e.width, e.height, 1};
        vkCmdCopyImageToBuffer(cmd, source.handle, source.layout, copy->handle, 1, &region);
    }
    if (chain && blit()) {
        auto& dst = images[current];
        dst.to(cmd, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL);
        VkImageBlit regions[2]{};
        uint32_t layers=source.layers;
        for (uint32_t eye = 0; eye < layers; ++eye) {
            auto& r = regions[eye];
            r.srcSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, eye, 1};
            r.srcOffsets[1] = {int32_t(source.extent.width), int32_t(source.extent.height), 1};
            r.dstSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1};
            r.dstOffsets[0].x = int32_t(size.width * eye / layers);
            r.dstOffsets[1] = {int32_t(size.width * (eye + 1) / layers), int32_t(size.height), 1};
        }
        vkCmdBlitImage(cmd, source.handle, source.layout, dst.handle, dst.layout, layers, regions,
            fixed.width ? VK_FILTER_LINEAR : VK_FILTER_NEAREST);
    }
    if (chain) images[current].to(cmd, VK_IMAGE_LAYOUT_PRESENT_SRC_KHR);
    check(vkEndCommandBuffer(cmd), "End output copy");
    QueueBatch batch{"desktop-output", cmd};
    if (chain && blit()) {
        batch.wait.semaphore = available[slot];
        batch.wait.stageMask = VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT;
    }
    if (chain) {
        batch.signal.semaphore = done[current];
        batch.signal.stageMask = VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT;
    }
    Point result;
    check(dev.submit(batch, result), "Submit output copy");
    return result;
}
}
