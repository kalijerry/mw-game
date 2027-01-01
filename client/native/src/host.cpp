#include "host.hpp"
#include <algorithm>
#include <cstring>

namespace desktop {
Host::~Host() {
    if (dev.dev) dev.drain();
}

void Host::init(const MwConfig& c, std::filesystem::path folder) {
    ensure(c.width && c.height && !c.reserved && c.flags < 32, "Invalid host configuration");
    config.hwnd = c.hwnd;
    program.folder = std::move(folder);
    program.dual = c.flags & MW_DUAL;
    program.counters = c.flags & MW_COUNTERS;
    program.extension = c.flags & MW_EXTENSION;
    display.init(c);
    channel.start(c);
    report.host = this;
    report.gpu_ms = -1;
    report.storage_limit = uint32_t(std::min<uint64_t>(dev.props.limits.maxStorageBufferRange, dev.maxBufferSize) & ~3ull);
    report.vendor = dev.props.vendorID;
    report.device = dev.props.deviceID;
    report.driver = dev.props.driverVersion;
    std::snprintf(report.message, sizeof(report.message), "%s", dev.props.deviceName);
    resize(c);
    ensure(display.size.width && display.size.height, "Empty initial display");
    auto& slot = begin();
    slot.serial = 0;
    stream.update(slot, {}, &views);
    MwFrame empty{};
    stream.local(slot, empty);
    program.install(views, stream, empty, display.format);
    if (!program.extension) report.flags &= ~MW_EXTENSION;
    maskDirty = resized = false;
}

void Host::collect(Flight& slot, bool wait) {
    if (!slot.last) return;
    auto status = slot.last.query(dev.dev);
    if (status == VK_NOT_READY && !wait) return;
    if (status == VK_NOT_READY) {
        auto start = Clock::now();
        status = dev.wait(slot.last, 10000000000ull);
        report.wait_ms += elapsed(start);
    }
    check(status, "Retire frame");
    if (slot.rendered) {
        auto r = *slot.rendered;
        auto& s = *program.session;
        ensure(s.ready(program.unit, r), "Expired frame receipt");
        if (slot.serial >= report.gpu_serial) {
            report.gpu_ms = float(s.gpuMilliseconds(program.unit, r).value_or(-1.));
            channel.complete(slot, report.gpu_ms, program);
            report.gpu_frame = slot.frame;
            report.gpu_world = slot.world;
            report.gpu_serial = slot.serial;
            const auto count = s.timedStepCount(program.unit);
            std::fill_n(report.steps, 8, 0.f);
            if (count == 8 || (program.extension && count == 9)) {
                double samples[9]{};
                // 可选调色程序在可见性之后执行，计入对应的分块着色时间。
                if (s.stepMilliseconds(program.unit, r, std::span(samples, count))) {
                    for (uint32_t i = 0; i < count; ++i)
                        report.steps[i - uint32_t(count == 9 && i > 1)] += float(samples[i]);
                }
            }
            if (program.counters) {
                auto data = s.read(program.unit, r, s.plan(program.unit).output("stats"));
                ensure(data && data->size() == 16, "No tile measurements");
                std::memcpy(report.groups, data->data(), 8);
                std::memcpy(report.drawn, data->data() + 8, 8);
            }
        }
    }
    report.completed = std::max(report.completed, slot.serial);
    slot.rendered.reset();
    slot.last = {};
    slot.retired.clear();
    // 载入整套图块的临时空间很大，不让三个帧槽都常驻峰值。
    if (slot.staging.bytes > (16u << 20)) slot.staging = Buffer{};
}

void Host::poll() {
    if (program.session) program.session->poll();
    for (auto& slot : flights) collect(slot, false);
    report.capture = 0;
    if (!shots.empty() && shots.front().end.query(dev.dev) == VK_SUCCESS)
        report.capture = shots.front().id;
    report.failures = dev.validationErrors.load() + dev.validationWarnings.load();
    channel.poll();
}

void Host::resize(const MwConfig& c) {
    ensure(config.hwnd == c.hwnd && program.dual == bool(c.flags & MW_DUAL), "Display identity changed");
    ensure(!c.reserved && c.flags < 32, "Invalid resize flags");
    if (config.width && config.height)
        ensure(((config.flags ^ c.flags) & ~MW_VSYNC) == 0, "Device settings require a new host");
    const auto pixels = items<uint8_t>(c.visibility);
    auto w = std::max(1u, c.width / (program.dual ? 2u : 1u));
    ensure(w <= 16384 && c.height <= 16384, "Invalid eye size");
    ensure(pixels.empty() || (c.width && c.height &&
           pixels.size() == uint64_t(w) * c.height * (program.dual ? 2 : 1)), "Visibility mask size mismatch");
    if (display.chain || display.targets[0].handle) {
        for (auto& f : flights) collect(f, true);
        if (display.chain) check(dev.drain(), "Retire display");
    }
    display.resize(c);
    if (&c != &config) {
        visibility.assign(pixels.begin(), pixels.end());
        config = c;
        config.visibility = {visibility.data(), visibility.size()};
    }
    report.width = display.size.width;
    report.height = display.size.height;
    report.mode = display.mode;
    report.flags = c.flags & (program.extension ? ~0u : ~MW_EXTENSION);
    if (!report.width || !report.height) return;
    views.build(display.size, c);
    report.tiles[0] = views.active[0];
    report.tiles[1] = views.active[1];
    maskDirty = resized = true;
}

Flight& Host::begin() {
    report.wait_ms = report.upload_ms = report.submit_ms = 0;
    report.present_ms = report.acquire_ms = report.graph_ms = report.plan_ms = 0;
    report.rendered = 0;
    auto& slot = flights[next++ % Frames];
    collect(slot, true);
    slot.reset();
    slot.bytes = slot.capture = 0;
    slot.serial = report.submitted + 1;
    return slot;
}

void Host::upload(const MwDelta& delta) {
    auto& slot = begin();
    auto start = Clock::now();
    report.upload = stream.update(slot, delta, nullptr);
    if (slot.last) report.submitted = slot.serial;
    report.sequence = delta.sequence;
    report.world = delta.world;
    report.upload_ms = elapsed(start);
}

void Host::submit(MwFrame f) {
    const auto started = Clock::now();
    if (display.stale) resize(config);
    if (!display.size.width || !display.size.height) {
        upload(f.delta);
        return;
    }
    views.apply(f);
    auto& slot = begin();
    slot.frame = f.frame;
    slot.world = f.delta.world;
    if (channel.epoch != int64_t(f.delta.world + 1)) {
        channel.epoch = int64_t(f.delta.world + 1);
        channel.status.gpu.reset();
    }
    f.view[11][2] = float(channel.status.style);
    f.view[14][0] = program.counters ? 1.f : 0.f;
    auto uploadStart = Clock::now();
    slot.bytes = stream.update(slot, f.delta, maskDirty ? &views : nullptr);
    maskDirty = false;
    stream.local(slot, f);
    report.upload = slot.bytes;
    report.upload_ms = elapsed(uploadStart);
    if (resized || program.changed(stream, f)) {
        auto planStart = Clock::now();
        for (auto& previous : flights) if (&previous != &slot) collect(previous, true);
        program.install(views, stream, f, display.format);
        if (!program.extension) report.flags &= ~MW_EXTENSION;
        resized = false;
        report.plan_ms = elapsed(planStart);
    }
    const uint32_t index = uint32_t(&slot - flights.data());
    auto acquireStart = Clock::now();
    if (!display.acquire(index)) {
        if (slot.last) report.submitted = slot.serial;
        return;
    }
    report.acquire_ms = elapsed(acquireStart);
    auto graphStart = Clock::now();
    auto dst = display.destination(index, f.capture != 0);
    slot.rendered = program.execute(slot, stream, f, dst, slot.serial);
    report.graph_ms = elapsed(graphStart);
    slot.last = slot.rendered->point;
    Capture* shot = nullptr;
    if (f.capture) {
        shot = &shots.emplace_back();
        shot->id = f.capture;
        shot->eyes = views.eyes;
        shot->size = views.size;
        shot->format = display.format;
    }
    slot.last = display.finish(index, slot.output, shot ? &shot->data : nullptr);
    if (shot) {
        shot->end = slot.last;
        slot.capture = shot->data.bytes;
    }
    report.submitted = slot.serial;
    report.frame = f.frame;
    report.world = f.delta.world;
    report.sequence = f.delta.sequence;
    report.rendered = 1;
    auto presentStart = Clock::now();
    display.present();
    report.present_ms = elapsed(presentStart);
    report.submit_ms = elapsed(started);
    if ((slot.serial & 15) == 1 || program.counters) {
        VmaBudget heaps[VK_MAX_MEMORY_HEAPS]{};
        vmaGetHeapBudgets(dev.allocator, heaps);
        VkPhysicalDeviceMemoryProperties props{};
        vkGetPhysicalDeviceMemoryProperties(dev.gpu, &props);
        report.gpu_bytes = 0;
        for (uint32_t i = 0; i < props.memoryHeapCount; ++i)
            if (props.memoryHeaps[i].flags & VK_MEMORY_HEAP_DEVICE_LOCAL_BIT)
                report.gpu_bytes += heaps[i].statistics.allocationBytes;
    }
    channel.publish(f, report);
}

void Host::pixels(const MwPixels& p) {
    ensure(!shots.empty() && p.capture == report.capture && p.capture, "Screenshot is not ready");
    auto& s = shots.front();
    ensure(p.dst && p.capacity >= s.data.bytes, "Insufficient screenshot storage");
    s.data.invalidate();
    auto src = static_cast<const uint32_t*>(s.data.mapped);
    auto dst = static_cast<uint8_t*>(p.dst);
    for (uint32_t eye = 0; eye < s.eyes; ++eye) {
        for (uint32_t y = 0; y < s.size.height; ++y) {
            auto row = dst + size_t(y * s.eyes + eye) * s.size.width * 4;
            std::memcpy(row, src, s.size.width * 4);
            src += s.size.width;
            if (s.format == VK_FORMAT_B8G8R8A8_UNORM)
                for (uint32_t x = 0; x < s.size.width; ++x) std::swap(row[x*4], row[x*4+2]);
        }
    }
    shots.pop_front();
    report.capture = 0;
}

void Host::run(uint32_t op, const void* data, uint32_t size, MwReply& result) {
    auto input = [&]<class T>() -> const T& {
        ensure(data && size == sizeof(T), "Native request size mismatch");
        return *static_cast<const T*>(data);
    };
    poll();
    switch (op) {
    case MW_SUBMIT: submit(input.operator()<MwFrame>()); break;
    case MW_RESIZE: resize(input.operator()<MwConfig>()); break;
    case MW_PIXELS: pixels(input.operator()<MwPixels>()); break;
    case MW_UPLOAD: upload(input.operator()<MwDelta>()); break;
    case MW_POLL: break;
    default: throw std::runtime_error("Unknown native request");
    }
    result = report;
}
}
