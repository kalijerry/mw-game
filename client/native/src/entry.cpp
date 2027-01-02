#include "packs/package.hpp"
#include <cstdio>

namespace {
std::filesystem::path location() {
    HMODULE module{};
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
            GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, reinterpret_cast<LPCWSTR>(&location), &module))
        throw std::runtime_error("Cannot identify the native host");
    std::wstring path(32768, L'\0');
    DWORD n = GetModuleFileNameW(module, path.data(), DWORD(path.size()));
    if (!n || n == path.size()) throw std::runtime_error("Cannot locate the native package");
    path.resize(n);
    return std::filesystem::path(path).parent_path();
}
}

extern "C" __declspec(dllexport) int32_t mw_render_v1(uint32_t abi, uint32_t op, void* handle,
    const void* input, uint32_t size, MwReply* reply, uint32_t outSize) noexcept {
    using namespace desktop;
    if (abi != 1 || !reply || outSize != sizeof(MwReply)) return -2;
    *reply = {};
    try {
        if (op==MW_PACK) {
            ensure(input && size==sizeof(MwRequest),"Invalid lighting request");
            packs::request(location(),*static_cast<const MwRequest*>(input));
        } else if (op == MW_OPEN || op==MW_OPEN_CLIENT) {
            ensure(!handle && input && size == (op==MW_OPEN ? sizeof(MwConfig) : sizeof(MwClient)), "Invalid open request");
            std::optional<nlohmann::json> settings;
            if (op==MW_OPEN_CLIENT) settings=packs::parse(static_cast<const MwClient*>(input)->profile);
            auto& config=op==MW_OPEN_CLIENT ? static_cast<const MwClient*>(input)->config : *static_cast<const MwConfig*>(input);
            std::unique_ptr<Host> h;
            unsigned disabled=0;
            bool both=false;
            for (;;) {
                h=std::make_unique<Host>();
                try {
                    h->init(config,location(),disabled,settings ? &*settings : nullptr);
                    break;
                } catch (const std::exception& e) {
                    if (!h->attempted || disabled==3) throw;
                    if (!disabled && h->generating() && h->scaling()) {
                        both=true;
                        disabled=2;
                    } else if (both && disabled==2) disabled=1;
                    else if (h->generating() || h->scaling()) disabled=3;
                    else throw;
                    std::fprintf(stderr,"Reconstruction fallback %u: %s\n",disabled,e.what());
                    h.reset();
                }
            }
            h->run(MW_POLL, nullptr, 0, *reply);
            reply->host = h.release();
        } else {
            auto h = static_cast<Host*>(handle);
            ensure(h, "Missing native host");
            if (op == MW_CLOSE) delete h;
            else h->run(op, input, size, *reply);
        }
        return 0;
    } catch (const std::exception& e) {
        std::snprintf(reply->message, sizeof(reply->message), "%s", e.what());
    } catch (...) {
        std::snprintf(reply->message, sizeof(reply->message), "Unexpected renderer failure");
    }
    return -1;
}
