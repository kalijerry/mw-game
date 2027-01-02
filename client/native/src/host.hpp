#pragma once
#include "host.h"
#include "../reconstruction/shared.hpp"
#include "gpu/Device.hpp"
#include "renderer/Session.hpp"
#include "runtime/control/Port.hpp"
#include <array>
#include <nlohmann/json_fwd.hpp>
#include <chrono>
#include <deque>
#include <filesystem>
#include <optional>
#include <vector>
#include <map>
#include <cstdio>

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
    VkExtent2D size{}, output{};
    bool upscale{};
    uint32_t scale=100, percent=67;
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
    VkExtent2D size{}, fixed{};
    VkExtent2D output() const { return fixed.width ? fixed : size; }
    bool blit() const { return dual || size.width!=output().width || size.height!=output().height; }
    VkFormat format = VK_FORMAT_R8G8B8A8_UNORM;
    VkPresentModeKHR mode{};
    uint32_t current{};
    bool upscale{}, proxy{};
    uint32_t scale=100, percent=67;
    bool stale{}, dual{}, hdr{}, wantHDR{}, requestQuery{}, advanced{};
    std::vector<Image> images;
    std::vector<VkSemaphore> done;
    std::array<VkSemaphore, Frames> available{};
    std::array<Image, Frames> targets;
    void device(DeviceBootstrap&,bool,const std::filesystem::path&);
    void init(const MwConfig&,const std::filesystem::path&);
    void resize(const MwConfig&);
    void clear();
    ~Display();
    bool acquire(uint32_t);
    Destination destination(uint32_t, bool);
    void present();
    Point finish(uint32_t, VkCommandBuffer, Buffer*);
};

uint64_t deviceBytes(Device&);
uint64_t deviceCapacity(Device&);
struct Hierarchy;
struct Flight {
    Device& dev;
    VkCommandPool pool{};
    VkCommandBuffer transfer{}, output{}, build{}, parts{};
    std::shared_ptr<Hierarchy> scene;
    Memory prior;
    std::vector<std::byte> oldRows;
    LightingFrame reconstruction{};
    uint32_t builds{}, updates{}, refits{}, topBuilds{}, pages{}, shared{};
    VkQueryPool buildClock{};
    uint64_t resident{}, scratch{}, deviceBytes{}, timestamp{};
    float waitMs{};
    float buildMs{}, cpuMs{}, planMs{}, sceneGpu{};
    bool measured{}, reused{};
    uint32_t preset{}, debug{}, revision{};
    const char* resetReason{};
    std::string overrides;
    float exposure{};
    bool taa{}, denoise{}, query{};
    unsigned visible[2]{};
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
    void reset(bool ray);
};

struct Stream {
    Device& dev;
    std::array<Memory, 5> memory;
    struct Range { uint32_t count{}, maximum{}; uint64_t version{}; };
    std::map<uint32_t, Range> positions, topology;
    bool query{}, advanced{};
    gpu::RayBudget rayBudget{};
    void reserveLighting();
    void track(const MwDelta&);
    std::array<Point, 5> writes{};
    std::array<uint64_t, 5> versions{};
    std::array<uint32_t, 5> minimum{8<<20,4<<20,1<<20,8<<20,1<<16};
    std::array<uint32_t, 5> localSize{512, 1<<19, 1<<20, 1<<22, 1024};
    uint64_t world{}, sequence{};
    uint64_t update(Flight&, const MwDelta&, const Views*);
    void local(Flight&, const MwFrame&);
};

struct Record {
    VkTransformMatrixKHR transform;
    float bounds[4];
    uint32_t vertex, index, length, flags;
};
static_assert(sizeof(Record) == 80);

namespace packs { struct Bundle; }
struct Advanced {
    bool upscale{}, generate{}, vsync{};
    uint64_t hwnd{};
    SetLightingFrame setFrame{};
    void module(const MwConfig&,Display&,unsigned);
    void describe(Flight&);
    const char* planDigest(bool) const;
    std::string variant(bool dual,bool trace) const;
    bool developer{}, managed{}, allow=true;
    Clock::time_point nextPoll{};
    std::filesystem::file_time_type checked{};
    std::string inspection;
    bool active{}, query{}, hdr{}, history{}, denoise=true, taa=true;
    unsigned quality=3, debug{}, ordinal{};
    float exposure=1;
    std::array<float,48> look{};
    const char* invalid="graph";
    uint32_t revision{};
    std::string overrides;
    float frame[66][4]{};
    void environment(const MwFrame&);
    uint64_t world{}, number{};
    std::vector<Record> objects, remapped;
    bool sameObjects{};
    std::shared_ptr<Image> blank;
    std::shared_ptr<Hierarchy> scene;
    void openDetail();
    std::unique_ptr<FILE, decltype(&std::fclose)> detail{nullptr,std::fclose};
    void configure(Display&);
    void appearance();
    void tune(const nlohmann::json&);
    void prepare(Flight&, const MwFrame&, const Views&);
    bool canTrace(const MwFrame&, const Stream&, unsigned level, bool allowed) const;
    void accept(const MwFrame&);
    void initial(Device&, const Views&, Session&, Unit, std::span<HostValue>);
    void publish(Session&, Unit, Receipt, std::span<HostValue>);
    gpu::RayScene::View acceleration(Device&, Flight&, const Stream&, const MwFrame&);
    void retire(Flight&);
    void measure(Flight&, Session&, Unit, MwReply&, std::span<const double>);
};

struct Program {
    Device& dev;
    std::shared_ptr<packs::Bundle> bundle;
    std::unique_ptr<Session> session;
    Unit unit{};
    std::vector<HostValue> values;
    Advanced advanced;
    std::map<std::string,std::pair<std::string,std::string>> live;
    uint32_t slots = 64, glass = 1024, drawBatches{};
    std::array<uint32_t, 10> widths{};
    std::filesystem::path folder;
    bool counters{}, dual{}, extension{};
    bool changed(const Stream&, const MwFrame&) const;
    void install(const Views&, const Stream&, const MwFrame&, VkFormat);
    Receipt execute(Flight&, const Stream&, const MwFrame&, Destination, uint64_t, gpu::RayScene::View);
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
    bool maskDirty = true, resized = true, managed{};
    float skyExposure=1,skyColor=1;
    void sky(MwFrame&) const;
    void tune(const nlohmann::json&);
    void profile(const nlohmann::json&);
    void clientReport(MwReply&) const;
    void collect(Flight&, bool);
    void retireAll(bool wait, Flight* skip=nullptr);
    void resize(const MwConfig&);
    gpu::RayScene::View trace(Flight&, const MwFrame&);
    void reload(Flight&, const MwFrame&);
    void inspect(Flight&) noexcept;
    void submit(MwFrame);
    void upload(const MwDelta&);
    void pixels(const MwPixels&);
    Flight& begin();
    void poll();
public:
    bool attempted{};
    bool generating() const { return program.advanced.generate; }
    bool scaling() const { return program.advanced.upscale; }
    ~Host();
    void init(const MwConfig&, std::filesystem::path, unsigned disabled,const nlohmann::json* settings);
    void run(uint32_t, const void*, uint32_t, MwReply&);
};
}
