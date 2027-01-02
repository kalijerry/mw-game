#include "host.hpp"
#include <cstdlib>

namespace desktop {
void Channel::start(const MwConfig& c) {
    if (auto name = std::getenv("MW_NATIVE_PIPE"); name && *name) {
        ensure(control::validChannel(name), "Invalid local diagnostics channel");
        port.emplace(name);
    }
    status.view = c.flags & MW_DUAL ? wire::RuntimeView::Pair : wire::RuntimeView::Left;
    status.desktop = c.hwnd != 0;
    status.realtime = true;
}
void Channel::poll() {
    if (!port) return;
    using namespace control;
    port->poll([&](const Request& r) noexcept {
        Reply reply{};
        auto& c = r.command;
        reply.id = c.id;
        reply.clockUs = control::now();
        reply.epoch = epoch;
        if (r.connection != port->connection() || (c.epoch && *c.epoch != epoch))
            reply.result = Result::Stale;
        else if (c.ttlMs && reply.clockUs - r.receivedUs > 1000ll * *c.ttlMs)
            reply.result = Result::Expired;
        else if (c.port || c.sampleUs) reply.result = Result::Disabled;
        else if (c.op == Op::Status) reply.result = Result::Snapshot;
        else if (c.op == Op::Subscribe || c.op == Op::Unsubscribe) reply.result = Result::Applied;
        else if (c.op == Op::Style && c.style) {
            status.style = *c.style;
            reply.result = Result::Applied;
        } else reply.result = Result::Disabled;
        reply.status = status;
        return reply;
    });
}
void Channel::publish(const MwFrame& input, const MwReply& reply) {
    if (!port) return;
    auto& f = status.sample.emplace();
    f.frame = input.frame;
    f.presentation = reply.submitted;
    f.tick = input.sim_ms;
    f.sampleSeconds = input.view[6][0];
    f.simulationSeconds = double(input.sim_ms) * .001;
    f.presented = true;
    f.cpuMs = reply.submit_ms;
    f.waitMs = reply.wait_ms + reply.acquire_ms;
    f.prepareMs = reply.upload_ms;
    f.recordMs = reply.graph_ms;
    auto& bus = status.bus.emplace();
    bus.world = input.delta.world;
    bus.publications = input.delta.sequence;
    bus.copiedBytes = reply.upload;
    bus.reservedBytes = reply.gpu_bytes;
}
void Channel::complete(const Flight& f, float ms, const Program& program) {
    if (!port || f.world + 1 != uint64_t(epoch)) return;
    // 每个图形步骤录制一次间接绘制。这里按命令批次计，不把槽位数当成可见物体数。
    auto readback = f.capture + (program.counters ? (program.advanced.active ? 80u : 16u) : 0u);
    status.gpu = wire::RuntimeGpu{int64_t(f.frame), ms, int64_t(f.bytes),
                                  int64_t(readback), program.drawBatches};
}
}
