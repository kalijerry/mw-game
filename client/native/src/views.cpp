#include "host.hpp"
#include <algorithm>
#include <cmath>

namespace desktop {
void Views::build(VkExtent2D window, const MwConfig& c) {
    eyes = c.flags & MW_DUAL ? 2 : 1;
    size = {std::max(1u, window.width / eyes), window.height};
    ensure(size.width && size.height && size.width <= 16384 && size.height <= 16384, "Invalid eye size");
    output=size;
    if (!upscale && !c.visibility.bytes && scale<100) {
        size.width=std::max(1u,(size.width*scale+50)/100);
        size.height=std::max(1u,(size.height*scale+50)/100);
    }
    if (upscale) {
        ensure(!c.visibility.bytes,"Scaling a custom lens requires a new native host");
        size.width=std::max(1u,(size.width*2+1)/3);
        size.height=std::max(1u,(size.height*2+1)/3);
    }
    columns = (size.width + 15) / 16;
    uint32_t rows = (size.height + 15) / 16, plane = rows * columns;
    auto pixels = items<uint8_t>(c.visibility);
    masked = !pixels.empty();
    const uint32_t w = std::max(1u, c.width/eyes), h = c.height;
    ensure(!masked || (w <= 16384 && h <= 16384 && pixels.size() == uint64_t(w) * h * eyes),
           "Visibility mask must match both eye extents");
    words.assign(4, 0);
    words[3] = plane;
    active[0] = active[1] = 0;
    std::vector<uint32_t> bits(masked ? 8 * plane * eyes : 0);
    // 镜片遮罩只在镜片或尺寸改变时整理一次。列表按眼连续，允许某只眼全空。
    for (uint32_t eye = 0; eye < eyes; ++eye) {
        for (uint32_t i = 0; i < plane; ++i) {
            uint32_t tile = plane * eye + i;
            bool any = !masked, partial = false;
            if (masked) {
                uint32_t x0 = i % columns * 16, y0 = i / columns * 16;
                for (uint32_t y = 0; y < 16 && y0 + y < size.height; ++y) {
                    // 窗口事件与表面尺寸可能相差一帧，仍保持两眼各自的镜片边界。
                    uint32_t line = (eye * h + (y0 + y) * h / size.height) * w;
                    for (uint32_t x = 0; x < 16 && x0 + x < size.width; ++x) {
                        if (!pixels[line + (x0 + x) * w / size.width]) {
                            partial = true;
                            continue;
                        }
                        any = true;
                        bits[8*tile + y/2] |= 1u << (x + (y&1)*16);
                    }
                }
            }
            if (any) {
                ++active[eye];
                // 只有轮廓上的分块需要逐像素查位图。
                words.push_back(tile | (partial ? 0x80000000u : 0u));
            }
        }
    }
    words[0] = active[0];
    words[1] = active[0] + active[1];
    words[2] = std::max(active[0], active[1]);
    words.insert(words.end(), bits.begin(), bits.end());
}

void Views::apply(MwFrame& f) const {
    auto& v = f.view;
    v[8][2] = float(size.width);
    v[8][3] = float(size.height);
    v[13][0] = float(eyes);
    v[13][1] = float(columns);
    v[13][2] = masked ? 1.f : 0.f;
    for (uint32_t eye = 0; eye < eyes; ++eye)
        for (float x : v[19 + 4 * eye]) ensure(std::isfinite(x) && x > 0, "Invalid eye field of view");
    for (auto& row : v) for (float x : row) ensure(std::isfinite(x), "Invalid camera value");
    auto count = [](float n) {
        ensure(n >= 0 && n <= (1<<24) && std::trunc(n) == n, "Invalid draw size");
        return uint32_t(n);
    };
    ensure(80ull * (count(v[7][0]) + count(v[7][1])) == f.objects.bytes &&
           32ull * count(v[8][0]) == f.hand.bytes && 4ull * count(v[8][1]) <= f.ui.bytes &&
           32ull * count(v[13][3]) == f.lamps.bytes && f.lamps.bytes <= 1024,
           "Draw data length mismatch");
}
}
