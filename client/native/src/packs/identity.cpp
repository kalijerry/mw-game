#include "package.hpp"
#include <wintrust.h>
#include <softpub.h>
#include <algorithm>
#include <cstring>

namespace desktop::packs {
namespace {
struct Image {
    std::string_view data;
    std::vector<IMAGE_SECTION_HEADER> sections;
    template<class T> T read(size_t offset) const {
        ensure(offset<=data.size() && data.size()-offset>=sizeof(T),"Truncated DLL");
        T value{};
        std::memcpy(&value,data.data()+offset,sizeof(T));
        return value;
    }
    size_t file(uint32_t address,size_t count,bool code=false) const {
        for (const auto& section:sections) {
            if (address<section.VirtualAddress) continue;
            size_t delta=address-section.VirtualAddress;
            if (delta>=section.SizeOfRawData || count>section.SizeOfRawData-delta) continue;
            size_t offset=section.PointerToRawData+delta;
            ensure(offset<=data.size() && data.size()-offset>=count,"Truncated export");
            ensure(!code || (section.Characteristics&IMAGE_SCN_MEM_EXECUTE),"Non-executable DLL entry");
            return offset;
        }
        throw std::runtime_error("DLL export outside image");
    }
    bool verify(std::span<const std::string> entries) {
        auto dos=read<IMAGE_DOS_HEADER>(0);
        ensure(dos.e_magic==IMAGE_DOS_SIGNATURE && dos.e_lfanew>0,"Invalid PE header");
        size_t start=size_t(dos.e_lfanew);
        auto nt=read<IMAGE_NT_HEADERS64>(start);
        const auto& head=nt.FileHeader;
        const auto& opt=nt.OptionalHeader;
        ensure(nt.Signature==IMAGE_NT_SIGNATURE && head.Machine==IMAGE_FILE_MACHINE_AMD64 &&
            (head.Characteristics&IMAGE_FILE_DLL) && opt.Magic==IMAGE_NT_OPTIONAL_HDR64_MAGIC &&
            head.NumberOfSections<=96 && opt.NumberOfRvaAndSizes<=16,"Expected x64 DLL");
        const auto& cert=opt.DataDirectory[IMAGE_DIRECTORY_ENTRY_SECURITY];
        bool signedImage=opt.NumberOfRvaAndSizes>IMAGE_DIRECTORY_ENTRY_SECURITY && (cert.VirtualAddress || cert.Size);
        if (entries.empty()) return signedImage;
        size_t pos=start+offsetof(IMAGE_NT_HEADERS64,OptionalHeader)+head.SizeOfOptionalHeader;
        for (unsigned i=0;i<head.NumberOfSections;i++,pos+=sizeof(IMAGE_SECTION_HEADER))
            sections.push_back(read<IMAGE_SECTION_HEADER>(pos));
        const auto& dir=opt.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
        ensure(opt.NumberOfRvaAndSizes && dir.Size>=sizeof(IMAGE_EXPORT_DIRECTORY),"Missing DLL exports");
        auto table=read<IMAGE_EXPORT_DIRECTORY>(file(dir.VirtualAddress,sizeof(IMAGE_EXPORT_DIRECTORY)));
        ensure(table.NumberOfNames<=65536 && table.NumberOfFunctions<=65536,"DLL export limit");
        auto names=file(table.AddressOfNames,4ull*table.NumberOfNames);
        auto indices=file(table.AddressOfNameOrdinals,2ull*table.NumberOfNames);
        auto funcs=file(table.AddressOfFunctions,4ull*table.NumberOfFunctions);
        for (const auto& name:entries) {
            bool found=false;
            for (size_t i=0;i<table.NumberOfNames;i++) {
                auto address=read<DWORD>(names+4*i);
                auto text=data.substr(file(address,1),256);
                auto length=text.find('\0');
                if (length==text.npos || text.substr(0,length)!=name) continue;
                auto index=read<WORD>(indices+2*i);
                ensure(index<table.NumberOfFunctions,"Invalid DLL export index");
                auto fn=read<DWORD>(funcs+4*index);
                ensure(fn<dir.VirtualAddress || fn-dir.VirtualAddress>=dir.Size,"Forwarded DLL entry");
                file(fn,1,true);
                found=true;
                break;
            }
            ensure(found,"Missing local render pass entry");
        }
        return signedImage;
    }
};

struct Signature {
    GUID policy=WINTRUST_ACTION_GENERIC_VERIFY_V2;
    WINTRUST_FILE_INFO file{sizeof(WINTRUST_FILE_INFO)};
    WINTRUST_DATA trust{sizeof(WINTRUST_DATA)};
    ~Signature() {
        trust.dwStateAction=WTD_STATEACTION_CLOSE;
        WinVerifyTrust(static_cast<HWND>(INVALID_HANDLE_VALUE),&policy,&trust);
    }
    Json query(const fs::path& path,HANDLE handle,bool signedImage) {
        file.pcwszFilePath=path.c_str();
        file.hFile=handle;
        trust.dwUIChoice=WTD_UI_NONE;
        trust.fdwRevocationChecks=WTD_REVOKE_NONE;
        trust.dwUnionChoice=WTD_CHOICE_FILE;
        trust.pFile=&file;
        trust.dwStateAction=WTD_STATEACTION_VERIFY;
        trust.dwProvFlags=WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE;
        LONG result=WinVerifyTrust(static_cast<HWND>(INVALID_HANDLE_VALUE),&policy,&trust);
        if (result==TRUST_E_NOSIGNATURE && !signedImage) return {{"state","unsigned"}};
        if (result==CERT_E_UNTRUSTEDROOT || result==CERT_E_CHAINING || result==CRYPT_E_REVOCATION_OFFLINE ||
            result==CERT_E_REVOCATION_FAILURE || result==CRYPT_E_NO_REVOCATION_CHECK)
            return {{"state","unverified"}};
        ensure(result==ERROR_SUCCESS,"Invalid code signature");
        auto data=WTHelperProvDataFromStateData(trust.hWVTStateData);
        auto signer=data ? WTHelperGetProvSignerFromChain(data,0,FALSE,0) : nullptr;
        if (!signer || !signer->csCertChain) return {{"state","unverified"}};
        auto certificate=signer->pasCertChain[0].pCert;
        wchar_t name[256]{};
        if (!certificate || CertGetNameStringW(certificate,CERT_NAME_SIMPLE_DISPLAY_TYPE,0,nullptr,name,256)<2)
            return {{"state","unverified"}};
        return {{"state","verified"},{"name",pathText(name)}};
    }
};
}
Json publisher(const fs::path& path,HANDLE handle,std::string_view bytes,std::span<const std::string> entries) {
    auto signedImage=Image{bytes}.verify(entries);
    return Signature{}.query(path,handle,signedImage);
}
}
