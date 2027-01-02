#pragma once
#include "host.h"
#include "gpu/Device.hpp"
#include "renderer/Session.hpp"
#include "runtime/control/Port.hpp"
#include <array>
#include <chrono>
#include <deque>
#include <filesystem>
#include <optional>
#include <vector>

namespace desktop {
using namespace studio;
using namespace studio::render;
using Clock = std::chrono::steady_clock;
using Memory = std::shared_ptr<Buffer>;
using Point = gpu::TimelinePoint;
inline float elapsed(Clock::time_point t) {
    return std::chrono::duration<float, std::milli>(Clock::now() - t).count();
}
inline void check(VkResult r, const char* reason) {
    if (r != VK_SUCCESS) throw std::runtime_error(std::string(reason) + " (" + std::to_string(r) + ")");
}
template<class T> std::span<const T> items(MwSpan data) {
    ensure((!data.bytes || data.data) && data.bytes % sizeof(T) == 0 && data.bytes <= UINT32_MAX,
           "Invalid native array");
    return {static_cast<const T*>(data.data), size_t(data.bytes/sizeof(T))};
}

struct Views {
    VkExtent2D size{};
    uint32_t eyes{}, active[2]{}, columns{};
    bool masked{};
    std::vector<uint32_t> words;
    void build(VkExtent2D, const MwConfig&);
    void apply(MwFrame&) const;
};

struct Display {
    Device& dev;
    VkSurfaceKHR surface{};
    VkSwapchainKHR chain{};
    VkExtent2D size{};
    VkFormat format = VK_FORMAT_R8G8B8A8_UNORM;
    VkPresentModeKHR mode{};
    uint32_t current{};
    bool stale{}, dual{};
    std::vector<Image> images;
    std::vector<VkSemaphore> done;
    std::array<VkSemaphore, Frames> available{};
    std::array<Image, Frames> targets;
    void init(const MwConfig&);
    void resize(const MwConfig&);
    void clear();
    ~Display();
    bool acquire(uint32_t);
    Destination destination(uint32_t, bool);
    void present();
    Point finish(uint32_t, VkCommandBuffer, Buffer*);
};

struct Flight {
    Device& dev;
    VkCommandPool pool{};
    VkCommandBuffer transfer{}, output{};
    Buffer staging;
    std::vector<Memory> retired;
    std::array<Memory, 5> local;
    // 映射显存不用于 CPU 比较。各帧槽保留上次的实例表和灯表。
    std::array<std::vector<std::byte>, 2> cached;
    Point last{};
    std::optional<Receipt> rendered;
    uint64_t serial{}, frame{}, world{}, bytes{}, capture{};
    explicit Flight(Device& d) : dev(d) {}
    ~Flight();
    void reset();
};

struct Stream {
    Device& dev;
    std::array<Memory, 5> memory;
    std::array<Point, 5> writes{};
    std::array<uint64_t, 5> versions{};
    std::array<uint32_t, 5> localSize{512, 1<<19, 1<<20, 1<<22, 1024};
    uint64_t world{}, sequence{};
    uint64_t update(Flight&, const MwDelta&, const Views*);
    void local(Flight&, const MwFrame&);
};

struct Program {
    Device& dev;
    std::unique_ptr<Session> session;
    Unit unit{};
    std::array<HostValue, 10> values;
    uint32_t slots = 64, glass = 1024, drawBatches{};
    std::array<uint32_t, 10> widths{};
    std::filesystem::path folder;
    bool counters{}, dual{}, extension{};
    bool changed(const Stream&, const MwFrame&) const;
    void install(const Views&, const Stream&, const MwFrame&, VkFormat);
    Receipt execute(Flight&, const Stream&, const MwFrame&, Destination, uint64_t);
};

struct Channel {
    std::optional<control::Port> port;
    control::Status status{};
    int64_t epoch = 1;
    void start(const MwConfig&);
    void poll();
    void publish(const MwFrame&, const MwReply&);
    void complete(const Flight&, float, const Program&);
};

struct Capture {
    uint64_t id{};
    Point end{};
    VkExtent2D size{};
    uint32_t eyes{};
    VkFormat format{};
    Buffer data;
};

class Host {
    Device dev;
    Display display{dev};
    Views views;
    Stream stream{dev};
    Program program{dev};
    Channel channel;
    std::array<Flight, Frames> flights{Flight(dev), Flight(dev), Flight(dev)};
    std::deque<Capture> shots;
    MwConfig config{};
    std::vector<uint8_t> visibility;
    MwReply report{};
    uint64_t next{};
    bool maskDirty = true, resized = true;
    void collect(Flight&, bool);
    void resize(const MwConfig&);
    void submit(MwFrame);
    void upload(const MwDelta&);
    void pixels(const MwPixels&);
    Flight& begin();
    void poll();
public:
    ~Host();
    void init(const MwConfig&, std::filesystem::path);
    void run(uint32_t, const void*, uint32_t, MwReply&);
};
}
