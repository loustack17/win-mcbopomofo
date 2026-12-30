#pragma once
// Linux stand-in for the few Win32 names the input engine sources use.
#include <cstdint>
#include <cstdlib>
#include <cwchar>
#define MAX_PATH 260
#define CSIDL_APPDATA 0x1a
#define SUCCEEDED(x) ((x) >= 0)
typedef long HRESULT; typedef unsigned long DWORD; typedef void* HANDLE; typedef void* HWND;
typedef void* HINSTANCE; typedef unsigned int UINT;
// The two folders come from the environment; without it there are none.
inline bool mcb_folder(const char* variable, wchar_t* out) {
  const char* value = std::getenv(variable);
  if (!value || std::mbstowcs(out, value, MAX_PATH) >= MAX_PATH) out[0] = 0;
  return out[0] != 0;
}
inline DWORD GetModuleFileNameW(void*, wchar_t* b, DWORD) { mcb_folder("MCB_EXE_PATH", b); return 0; }
inline HRESULT SHGetFolderPathW(void*, int, void*, DWORD, wchar_t* p) { return mcb_folder("MCB_APPDATA", p) ? 0 : -1; }
inline HINSTANCE GetModuleHandle(const void*) { return nullptr; }
#define MB_ICONHAND 0x10
#define SW_SHOW 5
extern "C" void mcb_beep();
extern "C" void mcb_open_url(const wchar_t* url);
inline int MessageBeep(unsigned) { mcb_beep(); return 1; }
inline void* ShellExecuteW(void*, const wchar_t*, const wchar_t* url, const wchar_t*, const wchar_t*, int) { mcb_open_url(url); return nullptr; }
#define VK_BACK 8
#define VK_TAB 9
#define VK_RETURN 13
#define VK_ESCAPE 27
#define VK_SPACE 32
#define VK_PRIOR 33
#define VK_NEXT 34
#define VK_END 35
#define VK_HOME 36
#define VK_LEFT 37
#define VK_UP 38
#define VK_RIGHT 39
#define VK_DOWN 40
#define VK_DELETE 46
#define VK_NUMPAD0 96
#define VK_NUMPAD1 97
#define VK_NUMPAD2 98
#define VK_NUMPAD3 99
#define VK_NUMPAD4 100
#define VK_NUMPAD5 101
#define VK_NUMPAD6 102
#define VK_NUMPAD7 103
#define VK_NUMPAD8 104
#define VK_NUMPAD9 105
#define VK_MULTIPLY 106
#define VK_ADD 107
#define VK_SUBTRACT 109
#define VK_DECIMAL 110
#define VK_DIVIDE 111
#define VK_OEM_1 186
#define VK_OEM_COMMA 188
#define VK_OEM_PERIOD 190
#define VK_OEM_2 191
#define VK_OEM_5 220
#define VK_OEM_7 222
