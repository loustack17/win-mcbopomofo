// What the trees take from Windows-only sources.
#include <codecvt>
#include <locale>
#include <string>
#include "Log.h"
#include "UTFHelper.h"
#include "SimpleConverter.hpp"
namespace McBopomofo {
std::wstring Utf8ToUtf16(const std::string& s) { std::wstring_convert<std::codecvt_utf8<wchar_t>> c; return c.from_bytes(s); }
std::string Utf16ToUtf8(const std::wstring& s) { std::wstring_convert<std::codecvt_utf8<wchar_t>> c; return c.to_bytes(s); }
size_t Utf8OffsetToUtf16Offset(const std::string&, size_t o) { return o; }
std::wstring LoadLocalizedStringW(HINSTANCE, UINT) { return L"resource"; }
LogMessageContext::LogMessageContext(const char* level) : level_(level) {}
LogMessageContext::~LogMessageContext() {}
}
// Fake OpenCC: visibly changes some texts and leaves others alone.
namespace opencc {
SimpleConverter::SimpleConverter(const std::string&) {}
std::string SimpleConverter::Convert(const std::string& s) const { return s.size() % 2 ? "c" + s : s; }
}
