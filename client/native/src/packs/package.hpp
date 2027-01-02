#pragma once
#include "../host.hpp"
#include "core/Document.hpp"
#include <set>

namespace desktop::packs {
using Json=nlohmann::json;
namespace fs=std::filesystem;

// 保持清单和来源目录的身份，宿主重建绘制图时仍会重新校验实际 DLL。
struct Locks {
    std::vector<HANDLE> files;
    std::set<fs::path> folders;
    Locks()=default;
    Locks(const Locks&)=delete;
    ~Locks() { for (auto h:files) CloseHandle(h); }
    HANDLE open(const fs::path&);
};
struct Bundle {
    Locks locks;
    fs::path root;
    Json plans=Json::object();
    std::map<unsigned,std::string> modules;
    void prepare(const fs::path& builtin,const Json& input);
    core::Document graph(core::Document&& original,const std::string& variant) const;
};
Json publisher(const fs::path&,HANDLE,std::string_view bytes,std::span<const std::string> entries);
Json scan(Locks&,const fs::path& root,const std::string& manifest,bool reconstruction);
void request(const fs::path&,const MwRequest&);
Json parse(MwSpan);
Json planList(bool);
}
