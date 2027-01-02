#include "package.hpp"
#include "plans.hpp"
#include <shobjidl.h>
#include <shlobj.h>

namespace desktop::packs {
namespace {
struct Release {
    void operator()(IUnknown* handle) const noexcept { handle->Release(); }
};
std::string owned(PWSTR raw) {
    std::unique_ptr<wchar_t,decltype(&CoTaskMemFree)> guard(raw,&CoTaskMemFree);
    return pathText(raw);
}
std::string choose(HWND window,const std::string& title) {
    struct Apartment {
        HRESULT status=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE);
        ~Apartment() { if (SUCCEEDED(status)) CoUninitialize(); }
    } com;
    ensure(SUCCEEDED(com.status) || com.status==RPC_E_CHANGED_MODE,"Desktop picker unavailable");
    IFileOpenDialog* picker=nullptr;
    ensure(SUCCEEDED(CoCreateInstance(CLSID_FileOpenDialog,nullptr,CLSCTX_INPROC_SERVER,
            IID_PPV_ARGS(&picker))),"Folder picker unavailable");
    std::unique_ptr<IFileOpenDialog,Release> dialog(picker);
    FILEOPENDIALOGOPTIONS options{};
    ensure(SUCCEEDED(dialog->GetOptions(&options)) &&
        SUCCEEDED(dialog->SetOptions(options|FOS_PICKFOLDERS|FOS_FORCEFILESYSTEM|FOS_PATHMUSTEXIST|
            FOS_NOCHANGEDIR|FOS_DONTADDTORECENT|FOS_NODEREFERENCELINKS)),"Folder picker options failed");
    dialog->SetTitle(utf8Path(title).c_str());
    auto result=dialog->Show(window);
    if (result==HRESULT_FROM_WIN32(ERROR_CANCELLED)) return {};
    IShellItem* selected=nullptr;
    PWSTR raw{};
    ensure(SUCCEEDED(result) && SUCCEEDED(dialog->GetResult(&selected)), "Folder selection unavailable");
    std::unique_ptr<IShellItem,Release> item(selected);
    ensure(SUCCEEDED(item->GetDisplayName(SIGDN_FILESYSPATH,&raw)),"Cannot select folder");
    return owned(raw);
}
Json dispatch(const fs::path& root,const Json& q) {
    auto op=q.at("op").get<std::string>();
    if (op=="features") {
        PWSTR data{};
        Json info={{"advanced",false},{"reconstruction",false},{"root",pathText(root)},{"local",""}};
        if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_LocalAppData,KF_FLAG_DEFAULT,nullptr,&data)))
            info["local"]=owned(data);
#ifdef MW_ADVANCED
        info["advanced"]=true;
#endif
#ifdef MW_RECONSTRUCTION
        info["reconstruction"]=true;
#endif
        return info;
    }
    if (op=="plans") return planList(q.value("advanced",false));
    if (op=="folder") return choose(reinterpret_cast<HWND>(q.at("window").get<uint64_t>()),q.at("title"));
    Locks locks;
    if (op=="reconstruction") return scan(locks,root,"reconstruction/pass.json",true);
    auto path=utf8Path(q.at("root").get<std::string>());
    locks.open(path/"lighting.json");
    if (op=="palette") return scan(locks,path,q.at("manifest"),false);
    if (op=="pack") return core::Document::read(path/"lighting.json",65536).root();
    throw std::runtime_error("Unknown lighting request");
}
}

Json parse(MwSpan span) {
    auto data=items<char>(span);
    ensure(!data.empty() && data.size()<=262144,"Invalid lighting message size");
    return core::Document::parse(std::string_view(data.data(),data.size()));
}
void request(const fs::path& root,const MwRequest& request) {
    auto result=dispatch(root,parse(request.input)).dump();
    ensure(request.output && result.size()<request.capacity,"Lighting response too long");
    std::memcpy(request.output,result.c_str(),result.size()+1);
}
}
