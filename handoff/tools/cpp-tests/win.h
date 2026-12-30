#pragma once
#include <windows.h>
#include <string>
#define VK_NUMPAD0 96
#define VK_NUMPAD9 105
#define VK_RETURN 13
#define VK_SPACE 32
#define VK_TAB 9
#define VK_LEFT 37
#define VK_OEM_1 186
#define MB_ICONHAND 0x10
inline int MessageBeep(unsigned) { return 1; }
inline DWORD GetPrivateProfileStringW(const wchar_t*, const wchar_t*, const wchar_t*, wchar_t*, DWORD, const wchar_t*) { return 0; }
inline int WritePrivateProfileStringW(const wchar_t*, const wchar_t*, const wchar_t*, const wchar_t*) { return 1; }
inline UINT GetPrivateProfileIntW(const wchar_t*, const wchar_t*, int, const wchar_t*) { return 0; }
#define VK_ADD 107
#define VK_BACK 8
#define VK_DECIMAL 110
#define VK_DELETE 46
#define VK_DIVIDE 111
#define VK_DOWN 40
#define VK_END 35
#define VK_ESCAPE 27
#define VK_HOME 36
#define VK_MULTIPLY 106
#define VK_NEXT 34
#define VK_NUMPAD1 97
#define VK_NUMPAD2 98
#define VK_NUMPAD3 99
#define VK_NUMPAD4 100
#define VK_NUMPAD5 101
#define VK_NUMPAD6 102
#define VK_NUMPAD7 103
#define VK_NUMPAD8 104
#define VK_OEM_2 191
#define VK_OEM_5 220
#define VK_OEM_7 222
#define VK_OEM_COMMA 188
#define VK_OEM_PERIOD 190
#define VK_PRIOR 33
#define VK_RIGHT 39
#define VK_SUBTRACT 109
#define VK_UP 38
