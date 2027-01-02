#include "package.hpp"
#include "plans.hpp"
#include "renderer/modules/Package.hpp"
#include <algorithm>

namespace desktop::packs {
namespace {
using namespace studio::render::modules;
using studio::render::modules::detail::fingerprint;
HANDLE pin(const fs::path& path,bool folder,std::vector<HANDLE>& keep) {
    DWORD flags=FILE_FLAG_OPEN_REPARSE_POINT | (folder ? FILE_FLAG_BACKUP_SEMANTICS : 0);
    auto h=CreateFileW(path.c_str(),folder ? FILE_READ_ATTRIBUTES : GENERIC_READ,
        FILE_SHARE_READ | (folder ? FILE_SHARE_WRITE : 0),nullptr,OPEN_EXISTING,flags,nullptr);
    if (h==INVALID_HANDLE_VALUE) throw std::runtime_error("Unavailable package item: "+pathText(path.filename()));
    keep.push_back(h);
    BY_HANDLE_FILE_INFORMATION info{};
    ensure(GetFileInformationByHandle(h,&info) && !(info.dwFileAttributes&FILE_ATTRIBUTE_REPARSE_POINT) &&
        bool(info.dwFileAttributes&FILE_ATTRIBUTE_DIRECTORY)==folder,"Links and redirected package items are not allowed");
    return h;
}
void pathCheck(std::string_view name) {
    ensure(!name.empty() && name.size()<=192 && name.ends_with(".json") &&
        name.find_first_not_of("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-./")==name.npos &&
        name.find("..")==name.npos && name[0]!='/' && name.find("//")==name.npos,"Invalid local manifest path");
}
void verifyOrder(const std::vector<std::vector<size_t>>& edges) {
    std::vector<unsigned char> state(edges.size());
    auto visit=[&](auto&& self,size_t i)->void {
        if (state.at(i)==2) return;
        ensure(!state[i],"Circular immediate dependency");
        state[i]=1;
        for (auto j:edges[i]) self(self,j);
        state[i]=2;
    };
    for (size_t i=0;i<state.size();i++) visit(visit,i);
}
}

HANDLE Locks::open(const fs::path& input) {
    auto path=input.lexically_normal();
    std::wstring drive=path.root_name();
    ensure(path.is_absolute() && drive.size()==2 && drive[1]==L':' &&
        GetDriveTypeW(path.root_path().c_str())==DRIVE_FIXED,"Select a local folder on a fixed drive");
    auto parent=path.root_path();
    for (const auto& part:path.parent_path().relative_path()) {
        ensure(part!=L".." && part.native().find(L':')==std::wstring::npos,"Invalid folder");
        parent/=part;
        if (folders.insert(parent).second) pin(parent,true,files);
    }
    return pin(path,false,files);
}

Json scan(Locks& locks,const fs::path& root,const std::string& manifest,bool reconstruction) {
    pathCheck(manifest);
    auto relative=utf8Path(manifest);
    locks.open(root/relative);
    auto package=modules::detail::read(root,manifest);
    auto meta=package.select(reconstruction ? "upscale" : "palette",1,1);
    std::vector<std::string> entries{meta.entryName};
    std::string generation=meta.manifestDigest;
    if (reconstruction) {
#ifdef MW_RECONSTRUCTION
        ensure(manifest=="reconstruction/pass.json" && meta.manifestDigest==pass_digest,
               "Reconstruction manifest changed");
        auto fg=package.select("frameGenerate",1,1);
        entries.push_back(fg.entryName);
        auto subset=[&](const char* other,const char* hash,const char* name) {
            locks.open(root/other);
            auto part=modules::describe(root,other,1,1,name);
            ensure(part.manifestDigest==hash && part.library.file==meta.library.file &&
                part.library.sha256==meta.library.sha256,"Reconstruction pass differs from bundle");
            for (auto& dep:part.dependencies)
                ensure(dep.external.empty() && std::ranges::any_of(meta.dependencies,[&](auto& d) {
                    return d.file==dep.file && d.sha256==dep.sha256;
                }),"Unknown reconstruction dependency");
            generation+=part.manifestDigest;
        };
        subset("reconstruction/sr.json",sr_digest,"upscale");
        subset("reconstruction/fg.json",fg_digest,"frameGenerate");
#else
        throw std::runtime_error("Reconstruction not installed");
#endif
    } else {
        ensure(package.passes.size()==1 && !meta.submitted && meta.viewMode=="independent" &&
            meta.maxBatch==1 && !meta.history,"Incompatible palette contract");
        for (auto& name:meta.requirements) ensure(name=="synchronization2","Unsupported local module requirement");
    }
    Json files=Json::array();
    std::vector<std::vector<size_t>> edges;
    uint64_t total{};
    auto checkFile=[&](const modules::Binary& item,bool main) {
        ensure(item.external.empty(),"External search directories are not permitted");
        auto rel=relative.parent_path()/utf8Path(item.file);
        auto path=root/rel;
        auto lock=locks.open(path);
        auto bytes=core::Document::readSource(path,256u<<20);
        total+=bytes.size();
        ensure(total<=1ull<<30,"Library set exceeds limit");
        if (fingerprint(bytes)!=item.sha256) throw std::runtime_error("SHA-256 mismatch: "+item.file);
        auto imports=modules::detail::checkImports(bytes,meta);
        if (!main) edges.push_back(std::move(imports));
        auto identity=publisher(path,lock,bytes,main ? std::span(entries) : std::span<std::string>{});
        files.push_back({{"path",rel.generic_string()},{"full",pathText(path)},{"size",bytes.size()},
            {"sha256",item.sha256},{"publisher",identity}});
    };
    checkFile(meta.library,true);
    for (const auto& dep:meta.dependencies) checkFile(dep,false);
    verifyOrder(edges);
    return {{"version",meta.implementation},{"manifest",fingerprint(generation)},
            {"digest",fingerprint(generation+files.dump())},{"files",files}};
}
}
