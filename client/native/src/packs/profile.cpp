#include "package.hpp"
#include "plans.hpp"
#include <cstdlib>
#include <cstring>

namespace desktop {
// 交互客户端只读取本次显式提交的数据。离线作者工具仍使用 MW_OPEN。
void Host::sky(MwFrame& f) const {
    for (unsigned row:{3u,4u}) {
        auto& c=f.view[row];
        float y=.2126f*c[0]+.7152f*c[1]+.0722f*c[2];
        for (unsigned i=0;i<3;i++) c[i]=std::max(0.f,(y+(c[i]-y)*skyColor)*skyExposure);
    }
}
void Host::tune(const nlohmann::json& input) {
    if (program.advanced.active) return program.advanced.tune(input);
    float ev=input.value("exposure",1.f),color=input.value("color",1.f);
    ensure(ev>=.125f && ev<=8 && color>=0 && color<=2,"Invalid sky color");
    skyExposure=ev;
    skyColor=color;
}
void Host::profile(const nlohmann::json& input) {
    auto& a=program.advanced;
    managed=a.managed=true;
    a.active=display.advanced=input.at("advanced").get<bool>();
    auto dev=std::getenv("MW_NATIVE_DEV");
    a.developer=dev && !std::strcmp(dev,"1");
#ifndef MW_ADVANCED
    ensure(!a.active,"Advanced lighting is not part of this build");
#endif
    if (a.active) {
        a.look.fill(-1.f);
        a.tune(input);
        display.scale=input.at("scale").get<uint32_t>();
        ensure(display.scale>=50 && display.scale<=100,"Invalid internal scale");
        display.percent=input.value("percent",67u);
        display.wantHDR=input.at("hdr");
        display.requestQuery=a.quality>=2 && a.allow;
        a.upscale=input.at("sr");
        a.generate=input.at("fg");
    }
    else tune(input);
    if (input.contains("output")) {
        auto& size=input.at("output");
        display.fixed={size.at(0).get<uint32_t>(),size.at(1).get<uint32_t>()};
        auto [w,h]=display.fixed;
        ensure(!w && !h || (w>=320 && w<=7680 && h>=180 && h<=4320 && uint64_t(w)*h<=16777216),
               "Invalid output resolution");
    }
    program.bundle=std::make_shared<packs::Bundle>();
    program.bundle->prepare(program.folder,input);
    if (!program.bundle->root.empty()) a.developer=false;
}
void Host::clientReport(MwReply& out) const {
    const auto& a=program.advanced;
    out.flags |= (a.active ? 32 : 0) | (a.upscale ? 64 : 0) | (a.generate ? 128 : 0) |
                 (display.hdr ? 256 : 0) | (stream.query ? 512 : 0) | (a.query ? 1024 : 0) |
                 (program.bundle && !program.bundle->modules.empty() ? 2048 : 0);
}
}
