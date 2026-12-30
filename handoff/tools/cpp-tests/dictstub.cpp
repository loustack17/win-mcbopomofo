#include "DictionaryService.h"
namespace McBopomofo {
DictionaryServices::DictionaryServices() {}
DictionaryServices::~DictionaryServices() {}
void DictionaryServices::load(const std::string&) {}
void DictionaryServices::lookup(const std::string&, size_t) {}
std::vector<std::string> DictionaryServices::names() const { return {}; }
}
#include <codecvt>
#include <locale>
#include "UTFHelper.h"
namespace McBopomofo {
std::string Utf16ToUtf8(const std::wstring& s) { std::wstring_convert<std::codecvt_utf8<wchar_t>> c; return c.to_bytes(s); }
}
