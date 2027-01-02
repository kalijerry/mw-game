#include "host.hpp"
#include "packs/package.hpp"
#include <algorithm>
#include <cstring>
#include <DirectXPackedVector.h>
#include <cmath>

namespace desktop {
Host::~Host() {
    if (dev.dev && dev.drain()==VK_SUCCESS) {
        try { retireAll(true); }
        catch (const std::exception& e) { std::fprintf(stderr,"Retiring display: %s\n",e.what()); }
    }
}

void Host::init(const MwConfig& c, std::filesystem::path folder,unsigned disabled,const nlohmann::json* settings) {
    ensure(c.width && c.height && !c.reserved && c.flags < 32, "Invalid host configuration");
    config.hwnd = c.hwnd;
    program.folder = std::move(folder);
    program.dual = c.flags & MW_DUAL;
    program.counters = c.flags & MW_COUNTERS;
    program.extension = c.flags & MW_EXTENSION;
    if (settings) profile(*settings); else program.advanced.configure(display);
    if (managed || program.advanced.active) program.extension=false;
    program.advanced.module(c,display,disabled);
    attempted=display.upscale || display.proxy;
    views.upscale=display.upscale;
    views.scale=display.scale;
    views.percent=display.percent;
    display.init(c,program.folder);
    stream.advanced=program.advanced.active;
    stream.query=display.requestQuery && dev.raySupport && dev.raySupport->queries;
    if (program.advanced.active) {
        stream.reserveLighting();
        if (dev.props.limits.maxDrawIndirectCount>=4096) program.slots=4096;
        std::fprintf(stderr,"Lighting quality=%u query=%u requested=%u\n",
            program.advanced.quality,stream.query,display.requestQuery);
    }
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
    program.advanced.openDetail();
}

void Host::poll() {
    if (program.session) program.session->poll();
    retireAll(false);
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
        retireAll(true);
        if (display.chain) check(dev.drain(), "Retire display");
    }
    if (!pixels.empty() && (display.proxy || display.upscale)) {
        program.values.clear();
        program.session.reset();
        program.advanced.upscale=display.upscale=views.upscale=false;
        program.advanced.generate=display.proxy=false;
        program.advanced.setFrame=nullptr;
        std::fprintf(stderr,"Lens mask introduced, retaining native resolution until restart\n");
    }
    const auto previous=display.size;
    const auto oldFormat=display.format;
    display.resize(c);
    if (program.advanced.generate) {
        program.advanced.vsync=(c.flags&MW_VSYNC)!=0;
        if (previous.width!=display.size.width || previous.height!=display.size.height ||
            oldFormat!=display.format) {
            program.advanced.setFrame=nullptr;
            program.values.clear();
            program.session.reset();
        }
    }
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
    views.build(display.output(), c);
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
    slot.reset(stream.query);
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
    if (program.advanced.active) program.advanced.environment(f);
    else if (managed) sky(f);
    views.apply(f);
    auto& slot = begin();
    slot.builds=slot.updates=slot.refits=slot.topBuilds=slot.pages=slot.shared=0;
    slot.resident=slot.scratch=0;
    slot.buildMs=slot.sceneGpu=0;
    slot.measured=false;
    slot.reconstruction={};
    auto& advanced=program.advanced;
    if (advanced.generate) {
        slot.reconstruction.window=advanced.hwnd;
        if (program.session && advanced.setFrame) advanced.setFrame(&slot.reconstruction,LightingStage::Prepare);
    }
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
        retireAll(true,&slot);
        program.install(views, stream, f, display.format);
        if (!advanced.query) for (auto& retired : flights) retired.scene.reset();
        if (!program.extension) report.flags &= ~MW_EXTENSION;
        resized = false;
        report.plan_ms = elapsed(planStart);
    }
    const uint32_t index = uint32_t(&slot - flights.data());
    reload(slot,f);
    auto scene=trace(slot,f);
    auto acquireStart = Clock::now();
    if (!display.acquire(index)) {
        advanced.history=false;
        advanced.invalid="acquire";
        if (slot.last) report.submitted = slot.serial;
        return;
    }
    report.acquire_ms = elapsed(acquireStart);
    if (program.advanced.active) {
        program.advanced.prepare(slot,f,views);
        report.upload=slot.bytes;
        // 帧 n+1 仍会采样 n 的历史。复用 n 的输出前，等待其最后一个读者。
        collect(flights[next % Frames],true);
        program.session->poll();
    }
    auto graphStart = Clock::now();
    auto dst = display.destination(index, f.capture != 0);
    slot.rendered = program.execute(slot, stream, f, dst, slot.serial, std::move(scene));
    report.graph_ms = elapsed(graphStart);
    slot.last = slot.rendered->point;
    if (!program.advanced.inspection.empty()) inspect(slot);
    Capture* shot = nullptr;
    if (f.capture) {
        shot = &shots.emplace_back();
        shot->id = f.capture;
        shot->eyes = views.eyes;
        shot->size = views.output;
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
    if ((slot.serial & 15) == 1 || program.counters) report.gpu_bytes=deviceBytes(dev);
    if (advanced.detail) {
        slot.timestamp=std::chrono::duration_cast<std::chrono::microseconds>(Clock::now().time_since_epoch()).count();
        slot.waitMs=report.wait_ms;
        if (display.chain) {
            slot.reconstruction.presented=display.stale ? 0 : 1;
            slot.reconstruction.presentMs=report.present_ms;
        }
    }
    slot.cpuMs=report.submit_ms;
    slot.deviceBytes=report.gpu_bytes;
    slot.planMs=report.plan_ms;
    channel.publish(f, report);
}

void Host::pixels(const MwPixels& p) {
    ensure(!shots.empty() && p.capture == report.capture && p.capture, "Screenshot is not ready");
    auto& s = shots.front();
    ensure(p.dst && p.capacity >= uint64_t(s.size.width)*s.size.height*s.eyes*4, "Insufficient screenshot storage");
    s.data.invalidate();
    auto src = static_cast<const uint32_t*>(s.data.mapped);
    auto dst = static_cast<uint8_t*>(p.dst);
    for (uint32_t eye = 0; eye < s.eyes; ++eye) {
        for (uint32_t y = 0; y < s.size.height; ++y) {
            auto row = dst + size_t(y * s.eyes + eye) * s.size.width * 4;
            if (s.format==VK_FORMAT_R16G16B16A16_SFLOAT) {
                auto half=reinterpret_cast<const uint16_t*>(src);
                for (uint32_t x=0;x<s.size.width;x++) {
                    for (uint32_t j=0;j<3;j++) {
                        float linear=DirectX::PackedVector::XMConvertHalfToFloat(half[x*4+j]);
                        row[x*4+j]=uint8_t(.5f+255.f*std::pow(std::clamp(linear*.4f,0.f,1.f),1.f/2.2f));
                    }
                    row[x*4+3]=255;
                }
                src+=2*s.size.width;
                continue;
            }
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
    case MW_TUNE: ensure(managed,"Unmanaged session"); tune(packs::parse(input.operator()<MwSpan>())); break;
    case MW_POLL: break;
    default: throw std::runtime_error("Unknown native request");
    }
    result = report;
    if (managed) clientReport(result);
}
}
