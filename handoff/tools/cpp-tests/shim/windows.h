#pragma once
#include <cstdint>
#include <cwchar>
#define MAX_PATH 260
#define CSIDL_APPDATA 0x1a
#define SUCCEEDED(x) ((x) >= 0)
typedef long HRESULT; typedef unsigned long DWORD; typedef void* HANDLE; typedef void* HWND;
inline DWORD GetModuleFileNameW(void*, wchar_t* b, DWORD) { b[0]=0; return 0; }
inline HRESULT SHGetFolderPathW(void*, int, void*, DWORD, wchar_t* p) { p[0]=0; return -1; }
typedef void* HINSTANCE; typedef unsigned int UINT;
