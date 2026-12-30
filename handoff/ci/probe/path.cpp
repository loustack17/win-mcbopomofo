#include <windows.h>
#include <cstdio>
#include <filesystem>
#include <string>
int main() {
  printf("code page %u\n", GetACP());
  const std::string utf8 = "C:\\\xE7\x8E\x8B\xE5\xB0\x8F\xE6\x98\x8E";
  try {
    const bool same = std::filesystem::path(utf8).wstring() == L"C:\\\u738B\u5C0F\u660E";
    printf("path from UTF-8: %s\n", same ? "right" : "WRONG");
  } catch (const std::exception& e) {
    printf("path from UTF-8: THROWS %s\n", e.what());
  }
}
