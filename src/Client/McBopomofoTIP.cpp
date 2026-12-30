// Copyright (c) 2026 and onwards The McBopomofo Authors.
//
// Permission is hereby granted, free of charge, to any person
// obtaining a copy of this software and associated documentation
// files (the "Software"), to deal in the Software without
// restriction, including without limitation the rights to use,
// copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the
// Software is furnished to do so, subject to the following
// conditions:
//
// The above copyright notice and this permission notice shall be
// included in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
// EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
// OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
// HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
// WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
// FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
// OTHER DEALINGS IN THE SOFTWARE.

#include "McBopomofoTIP.h"

#include <string>

#include "EditSession.h"
#include "Globals.h"
#include "LangBarButton.h"
#include "NamedPipe.h"
#include "NativeAsciiPolicy.h"
#include "StateEditSession.h"
#include "UTFHelper.h"

namespace {

constexpr GUID kShiftTogglePreservedKey = {
    0x913cd8b5, 0x935d, 0x4f6b, {0x8d, 0x32, 0xf0, 0x7a, 0xb6, 0xa0, 0x51, 0x29}};
constexpr TF_PRESERVEDKEY kShiftReleaseKey = {VK_SHIFT, TF_MOD_ON_KEYUP};

bool ReadDWORDCompartmentValue(ITfThreadMgr* threadMgr, REFGUID compartmentGuid,
                               DWORD* value) {
  if (!threadMgr || !value) {
    return false;
  }

  ITfCompartmentMgr* pCompMgr = nullptr;
  HRESULT hr =
      threadMgr->QueryInterface(IID_ITfCompartmentMgr, (void**)&pCompMgr);
  if (FAILED(hr)) {
    return false;
  }

  ITfCompartment* pComp = nullptr;
  hr = pCompMgr->GetCompartment(compartmentGuid, &pComp);
  pCompMgr->Release();
  if (FAILED(hr)) {
    return false;
  }

  VARIANT var;
  VariantInit(&var);
  hr = pComp->GetValue(&var);
  pComp->Release();
  if (FAILED(hr) || var.vt != VT_I4) {
    VariantClear(&var);
    return false;
  }

  *value = static_cast<DWORD>(var.lVal);
  VariantClear(&var);
  return true;
}

bool AdviseCompartmentSink(ITfThreadMgr* threadMgr, REFGUID compartmentGuid,
                           ITfCompartmentEventSink* sink, DWORD* cookie) {
  if (!threadMgr || !sink || !cookie) {
    return false;
  }

  ITfCompartmentMgr* pCompMgr = nullptr;
  HRESULT hr =
      threadMgr->QueryInterface(IID_ITfCompartmentMgr, (void**)&pCompMgr);
  if (FAILED(hr)) {
    return false;
  }

  ITfCompartment* pCompartment = nullptr;
  hr = pCompMgr->GetCompartment(compartmentGuid, &pCompartment);
  pCompMgr->Release();
  if (FAILED(hr)) {
    return false;
  }

  ITfSource* pSource = nullptr;
  hr = pCompartment->QueryInterface(IID_ITfSource, (void**)&pSource);
  if (SUCCEEDED(hr)) {
    hr = pSource->AdviseSink(IID_ITfCompartmentEventSink, sink, cookie);
    pSource->Release();
  }
  pCompartment->Release();
  return SUCCEEDED(hr);
}

void UnadviseCompartmentSink(ITfThreadMgr* threadMgr, REFGUID compartmentGuid,
                             DWORD* cookie) {
  if (!threadMgr || !cookie || *cookie == TF_INVALID_COOKIE) {
    return;
  }

  ITfCompartmentMgr* pCompMgr = nullptr;
  HRESULT hr =
      threadMgr->QueryInterface(IID_ITfCompartmentMgr, (void**)&pCompMgr);
  if (SUCCEEDED(hr)) {
    ITfCompartment* pCompartment = nullptr;
    hr = pCompMgr->GetCompartment(compartmentGuid, &pCompartment);
    pCompMgr->Release();
    if (SUCCEEDED(hr)) {
      ITfSource* pSource = nullptr;
      hr = pCompartment->QueryInterface(IID_ITfSource, (void**)&pSource);
      if (SUCCEEDED(hr)) {
        pSource->UnadviseSink(*cookie);
        pSource->Release();
      }
      pCompartment->Release();
    }
  }

  *cookie = TF_INVALID_COOKIE;
}

bool IsVirtualKeyDown(int vk) {
  return (GetKeyState(vk) & 0x8000) != 0 ||
         (GetAsyncKeyState(vk) & 0x8000) != 0;
}

bool IsCtrlPressed(const BYTE keyboardState[256]) {
  return (keyboardState[VK_CONTROL] & 0x80) != 0 ||
         (keyboardState[VK_LCONTROL] & 0x80) != 0 ||
         (keyboardState[VK_RCONTROL] & 0x80) != 0 ||
         IsVirtualKeyDown(VK_CONTROL) || IsVirtualKeyDown(VK_LCONTROL) ||
         IsVirtualKeyDown(VK_RCONTROL);
}

bool IsShiftPressed(const BYTE keyboardState[256]) {
  return (keyboardState[VK_SHIFT] & 0x80) != 0 ||
         (keyboardState[VK_LSHIFT] & 0x80) != 0 ||
         (keyboardState[VK_RSHIFT] & 0x80) != 0 || IsVirtualKeyDown(VK_SHIFT) ||
         IsVirtualKeyDown(VK_LSHIFT) || IsVirtualKeyDown(VK_RSHIFT);
}

bool IsServerHandledCtrlShortcutKey(WPARAM wParam) {
  switch (wParam) {
    case VK_OEM_COMMA:
    case VK_OEM_PERIOD:
    case '1':
    case VK_OEM_2:
    case VK_OEM_1:
    case VK_OEM_7:
    case VK_OEM_5:
      return true;
    default:
      return false;
  }
}

bool IsServerHandledShortcutKey(WPARAM wParam, const BYTE keyboardState[256]) {
  const bool ctrlPressed = IsCtrlPressed(keyboardState);
  return ctrlPressed && IsServerHandledCtrlShortcutKey(wParam);
}

bool IsStandaloneModifierKey(WPARAM wParam) {
  switch (wParam) {
    case VK_SHIFT:
    case VK_LSHIFT:
    case VK_RSHIFT:
    case VK_CONTROL:
    case VK_LCONTROL:
    case VK_RCONTROL:
      return true;
    default:
      return false;
  }
}

bool IsHostEditingKey(WPARAM wParam) {
  switch (wParam) {
    case VK_RETURN:
    case VK_ESCAPE:
    case VK_TAB:
    case VK_BACK:
    case VK_DELETE:
    case VK_LEFT:
    case VK_RIGHT:
    case VK_UP:
    case VK_DOWN:
    case VK_HOME:
    case VK_END:
    case VK_PRIOR:
    case VK_NEXT:
      return true;
    default:
      return false;
  }
}

bool IsNumberPadKey(WPARAM wParam) {
  return wParam >= VK_NUMPAD0 && wParam <= VK_DIVIDE;
}

bool IsShiftKey(WPARAM wParam) {
  switch (wParam) {
    case VK_SHIFT:
    case VK_LSHIFT:
    case VK_RSHIFT:
      return true;
    default:
      return false;
  }
}

bool IsAltPressed(const BYTE keyboardState[256]) {
  return (keyboardState[VK_MENU] & 0x80) != 0 ||
         (keyboardState[VK_LMENU] & 0x80) != 0 ||
         (keyboardState[VK_RMENU] & 0x80) != 0 || IsVirtualKeyDown(VK_MENU) ||
         IsVirtualKeyDown(VK_LMENU) || IsVirtualKeyDown(VK_RMENU);
}

bool IsOtherModifierPressed(const BYTE keyboardState[256]) {
  return IsCtrlPressed(keyboardState) || IsAltPressed(keyboardState) ||
         (keyboardState[VK_LWIN] & 0x80) != 0 ||
         (keyboardState[VK_RWIN] & 0x80) != 0 ||
         IsVirtualKeyDown(VK_LWIN) || IsVirtualKeyDown(VK_RWIN);
}

const char* DiagnosticKeyCategory(WPARAM key) {
  if (IsShiftKey(key)) return "shift";
  if (key == VK_SPACE) return "space";
  if (key >= 'A' && key <= 'Z') return "letter";
  if (key >= '0' && key <= '9') return "digit";
  if ((key >= VK_OEM_1 && key <= VK_OEM_3) ||
      (key >= VK_OEM_4 && key <= VK_OEM_8)) return "punctuation";
  return "other";
}

class KeyEventDiagnostic {
 public:
  KeyEventDiagnostic(const char* event, WPARAM key, ITfContext* context,
                     const BOOL* eaten)
      : event_(event), category_(DiagnosticKeyCategory(key)), eaten_(eaten) {
    LogDiagnostic("%s begin category=%s context=%p", event_, category_, context);
  }

  ~KeyEventDiagnostic() {
    LogDiagnostic("%s end category=%s eaten=%d", event_, category_, *eaten_);
  }

 private:
  const char* event_;
  const char* category_;
  const BOOL* eaten_;
};

bool GetFocusedContext(ITfThreadMgr* threadMgr, ITfContext** context) {
  if (!threadMgr || !context) {
    return false;
  }

  *context = nullptr;

  ITfDocumentMgr* pDocMgr = nullptr;
  if (FAILED(threadMgr->GetFocus(&pDocMgr)) || !pDocMgr) {
    return false;
  }

  HRESULT hr = pDocMgr->GetTop(context);
  pDocMgr->Release();
  return SUCCEEDED(hr) && *context != nullptr;
}

HWND GetContextWindow(ITfContext* context) {
  if (context) {
    ITfContextView* view = nullptr;
    if (SUCCEEDED(context->GetActiveView(&view)) && view) {
      HWND hwnd = nullptr;
      if (SUCCEEDED(view->GetWnd(&hwnd)) && hwnd) {
        view->Release();
        return hwnd;
      }
      view->Release();
    }
  }
  return GetFocus();
}

bool IsUsableLayoutRect(const RECT& rc) {
  return rc.bottom > rc.top &&
         (rc.left != 0 || rc.top != 0 || rc.right != 0 || rc.bottom != 0);
}

bool GetCaretFallbackRect(RECT* rect) {
  if (!rect) {
    return false;
  }

  GUITHREADINFO gti = {0};
  gti.cbSize = sizeof(GUITHREADINFO);
  if (!GetGUIThreadInfo(GetCurrentThreadId(), &gti) || !gti.hwndCaret) {
    return false;
  }

  RECT caretRect = gti.rcCaret;
  POINT topLeft = {caretRect.left, caretRect.top};
  POINT bottomRight = {caretRect.right, caretRect.bottom};
  ClientToScreen(gti.hwndCaret, &topLeft);
  ClientToScreen(gti.hwndCaret, &bottomRight);

  rect->left = topLeft.x;
  rect->top = topLeft.y;
  rect->right = bottomRight.x;
  rect->bottom = bottomRight.y;
  return IsUsableLayoutRect(*rect);
}

class CKeyLayoutEditSession : public CEditSessionBase {
 public:
  CKeyLayoutEditSession(ITfContext* context, RECT* rect, bool* hasRect)
      : CEditSessionBase(context), rect_(rect), hasRect_(hasRect) {}

  STDMETHODIMP DoEditSession(TfEditCookie ec) override {
    if (!rect_ || !hasRect_) {
      return E_INVALIDARG;
    }

    *hasRect_ = false;

    TF_SELECTION selection = {};
    ULONG fetched = 0;
    HRESULT hr = pContext_->GetSelection(ec, TF_DEFAULT_SELECTION, 1,
                                         &selection, &fetched);
    if (SUCCEEDED(hr) && fetched == 1 && selection.range) {
      ITfContextView* view = nullptr;
      if (SUCCEEDED(pContext_->GetActiveView(&view)) && view) {
        RECT rc = {0};
        BOOL clipped = FALSE;
        hr = view->GetTextExt(ec, selection.range, &rc, &clipped);
        if (SUCCEEDED(hr) && IsUsableLayoutRect(rc)) {
          *rect_ = rc;
          *hasRect_ = true;
        }
        view->Release();
      }
      selection.range->Release();
    }

    if (!*hasRect_) {
      *hasRect_ = GetCaretFallbackRect(rect_);
    }
    return S_OK;
  }

 private:
  RECT* rect_;
  bool* hasRect_;
};

bool GetKeyDownLayout(ITfContext* context, TfClientId clientId, RECT* rect) {
  if (!context || !rect) {
    return false;
  }

  bool hasRect = false;
  CKeyLayoutEditSession* session =
      new CKeyLayoutEditSession(context, rect, &hasRect);
  HRESULT editSessionResult = E_FAIL;
  HRESULT hr = context->RequestEditSession(
      clientId, session, TF_ES_SYNC | TF_ES_READ, &editSessionResult);
  session->Release();
  return SUCCEEDED(hr) && SUCCEEDED(editSessionResult) && hasRect;
}

std::string CurrentProcessNameUtf8() {
  wchar_t path[MAX_PATH];
  DWORD length = GetModuleFileNameW(nullptr, path, MAX_PATH);
  if (length == 0) {
    return "";
  }

  std::wstring processPath(path, length);
  size_t slash = processPath.find_last_of(L"\\/");
  if (slash != std::wstring::npos) {
    processPath.erase(0, slash + 1);
  }
  return McBopomofo::Utf16ToUtf8(processPath);
}

HRESULT SetCompositionText(ITfComposition* composition, TfEditCookie ec,
                           const std::string& text) {
  ITfRange* range = nullptr;
  HRESULT hr = composition->GetRange(&range);
  if (SUCCEEDED(hr)) {
    const std::wstring wideText = McBopomofo::Utf8ToUtf16(text);
    hr = range->SetText(ec, 0, wideText.c_str(),
                        static_cast<LONG>(wideText.length()));
    range->Release();
  }
  return hr;
}

}  // namespace

McBopomofoTIP::McBopomofoTIP()
    : cRef_(1),
      ptim_(nullptr),
      tid_(TF_CLIENTID_NULL),
      serverClientId_((static_cast<uint64_t>(GetCurrentProcessId()) << 32) |
                      GetCurrentThreadId()),
      dwThreadMgrEventSinkCookie_(TF_INVALID_COOKIE),
      dwThreadFocusSinkCookie_(TF_INVALID_COOKIE),
      dwOpenCloseCompartmentEventSinkCookie_(TF_INVALID_COOKIE),
      pComposition_(nullptr),
      pModeIconButton_(nullptr),
      pSwitchLangButton_(nullptr),
      pFullHalfButton_(nullptr) {
  DllAddRef();
}

McBopomofoTIP::~McBopomofoTIP() { DllRelease(); }

STDAPI McBopomofoTIP::QueryInterface(REFIID riid, void** ppvObj) {
  if (ppvObj == nullptr) {
    return E_INVALIDARG;
  }

  *ppvObj = nullptr;

  if (IsEqualIID(riid, IID_IUnknown) ||
      IsEqualIID(riid, IID_ITfTextInputProcessor) ||
      IsEqualIID(riid, IID_ITfTextInputProcessorEx)) {
    *ppvObj = static_cast<ITfTextInputProcessorEx*>(this);
  } else if (IsEqualIID(riid, IID_ITfKeyEventSink)) {
    *ppvObj = static_cast<ITfKeyEventSink*>(this);
  } else if (IsEqualIID(riid, IID_ITfCompositionSink)) {
    *ppvObj = static_cast<ITfCompositionSink*>(this);
  } else if (IsEqualIID(riid, IID_ITfDisplayAttributeProvider)) {
    *ppvObj = static_cast<ITfDisplayAttributeProvider*>(this);
  } else if (IsEqualIID(riid, IID_ITfThreadMgrEventSink)) {
    *ppvObj = static_cast<ITfThreadMgrEventSink*>(this);
  } else if (IsEqualIID(riid, IID_ITfThreadFocusSink)) {
    *ppvObj = static_cast<ITfThreadFocusSink*>(this);
  } else if (IsEqualIID(riid, IID_ITfCompartmentEventSink)) {
    *ppvObj = static_cast<ITfCompartmentEventSink*>(this);
  }

  if (*ppvObj) {
    AddRef();
    return S_OK;
  }

  return E_NOINTERFACE;
}

STDAPI_(ULONG) McBopomofoTIP::AddRef() { return InterlockedIncrement(&cRef_); }

STDAPI_(ULONG) McBopomofoTIP::Release() {
  LONG cr = InterlockedDecrement(&cRef_);
  if (cr == 0) {
    delete this;
  }
  return cr;
}

BOOL McBopomofoTIP::initKeyEventSink_() {
  ITfKeystrokeMgr* pKeystrokeMgr = nullptr;
  HRESULT hr =
      ptim_->QueryInterface(IID_ITfKeystrokeMgr, (void**)&pKeystrokeMgr);
  if (FAILED(hr)) {
    return FALSE;
  }

  hr = pKeystrokeMgr->AdviseKeyEventSink(
      tid_, static_cast<ITfKeyEventSink*>(this), TRUE);
  if (SUCCEEDED(hr)) {
    constexpr wchar_t description[] = L"Switch Chinese/English";
    HRESULT preserveResult = pKeystrokeMgr->PreserveKey(
        tid_, kShiftTogglePreservedKey, &kShiftReleaseKey, description,
        ARRAYSIZE(description) - 1);
    shiftPreservedKeyRegistered_ = SUCCEEDED(preserveResult);
    LogDiagnostic("preserve-shift result=0x%08X",
                  static_cast<unsigned int>(preserveResult));
  }
  pKeystrokeMgr->Release();
  return SUCCEEDED(hr);
}

void McBopomofoTIP::uninitKeyEventSink_() {
  if (!ptim_) {
    return;
  }

  ITfKeystrokeMgr* pKeystrokeMgr = nullptr;
  HRESULT hr =
      ptim_->QueryInterface(IID_ITfKeystrokeMgr, (void**)&pKeystrokeMgr);
  if (SUCCEEDED(hr)) {
    if (shiftPreservedKeyRegistered_) {
      pKeystrokeMgr->UnpreserveKey(kShiftTogglePreservedKey, &kShiftReleaseKey);
      shiftPreservedKeyRegistered_ = false;
    }
    pKeystrokeMgr->UnadviseKeyEventSink(tid_);
    pKeystrokeMgr->Release();
  }
}

BOOL McBopomofoTIP::initCompartmentEventSink_() {
  return AdviseCompartmentSink(ptim_, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE,
                               static_cast<ITfCompartmentEventSink*>(this),
                               &dwOpenCloseCompartmentEventSinkCookie_);
}

void McBopomofoTIP::uninitCompartmentEventSink_() {
  UnadviseCompartmentSink(ptim_, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE,
                          &dwOpenCloseCompartmentEventSinkCookie_);
}

BOOL McBopomofoTIP::initThreadMgrEventSink_() {
  ITfSource* pSource = nullptr;
  HRESULT hr = ptim_->QueryInterface(IID_ITfSource, (void**)&pSource);
  if (FAILED(hr)) {
    return FALSE;
  }

  hr = pSource->AdviseSink(IID_ITfThreadMgrEventSink,
                           static_cast<ITfThreadMgrEventSink*>(this),
                           &dwThreadMgrEventSinkCookie_);
  pSource->Release();
  return SUCCEEDED(hr);
}

void McBopomofoTIP::uninitThreadMgrEventSink_() {
  if (dwThreadMgrEventSinkCookie_ == TF_INVALID_COOKIE || !ptim_) {
    return;
  }

  ITfSource* pSource = nullptr;
  if (SUCCEEDED(ptim_->QueryInterface(IID_ITfSource, (void**)&pSource))) {
    pSource->UnadviseSink(dwThreadMgrEventSinkCookie_);
    pSource->Release();
  }
  dwThreadMgrEventSinkCookie_ = TF_INVALID_COOKIE;
}

BOOL McBopomofoTIP::initThreadFocusSink_() {
  ITfSource* pSource = nullptr;
  HRESULT hr = ptim_->QueryInterface(IID_ITfSource, (void**)&pSource);
  if (FAILED(hr)) {
    return FALSE;
  }

  hr = pSource->AdviseSink(IID_ITfThreadFocusSink,
                           static_cast<ITfThreadFocusSink*>(this),
                           &dwThreadFocusSinkCookie_);
  pSource->Release();
  return SUCCEEDED(hr);
}

void McBopomofoTIP::uninitThreadFocusSink_() {
  if (dwThreadFocusSinkCookie_ == TF_INVALID_COOKIE || !ptim_) {
    return;
  }

  ITfSource* pSource = nullptr;
  if (SUCCEEDED(ptim_->QueryInterface(IID_ITfSource, (void**)&pSource))) {
    pSource->UnadviseSink(dwThreadFocusSinkCookie_);
    pSource->Release();
  }
  dwThreadFocusSinkCookie_ = TF_INVALID_COOKIE;
}

STDAPI McBopomofoTIP::Activate(ITfThreadMgr* ptim, TfClientId tid) {
  return ActivateEx(ptim, tid, 0);
}

STDAPI McBopomofoTIP::ActivateEx(ITfThreadMgr* ptim, TfClientId tid,
                                 DWORD dwFlags) {
  UNREFERENCED_PARAMETER(dwFlags);
  // LogMessage("McBopomofoTIP::ActivateEx called with flags: %u", dwFlags);

  if (ptim == nullptr) {
    return E_INVALIDARG;
  }

  updateProcessDisabledState_();

  ptim_ = ptim;
  ptim_->AddRef();
  tid_ = tid;

  if (!initKeyEventSink_()) {
    // LogMessage("Failed to init KeyEventSink");
    return E_FAIL;
  }

  if (!initCompartmentEventSink_()) {
    // LogMessage("Failed to init CompartmentEventSink");
    return E_FAIL;
  }
  if (!initThreadMgrEventSink_()) {
    // LogMessage("Failed to init ThreadMgrEventSink");
    return E_FAIL;
  }
  if (!initThreadFocusSink_()) {
    // LogMessage("Failed to init ThreadFocusSink");
    return E_FAIL;
  }

  // Register LangBar button - must be created BEFORE setting compartment value
  // because SetValue triggers OnChange callback synchronously
  ITfLangBarItemMgr* pLangBarItemMgr = nullptr;
  if (SUCCEEDED(ptim_->QueryInterface(IID_ITfLangBarItemMgr,
                                      (void**)&pLangBarItemMgr))) {
    pModeIconButton_ = new CLangBarButton(this, GUID_LBI_INPUTMODE,
                                          CLangBarButton::Kind::ImeModeMenu);
    pSwitchLangButton_ = new CLangBarButton(
        this, GUID_LBI_SWITCH_LANG, CLangBarButton::Kind::SwitchLanguageToggle);
    pFullHalfButton_ = new CLangBarButton(this, GUID_LBI_FULL_HALF,
                                          CLangBarButton::Kind::FullHalfToggle);
    pSettingsButton_ = new CLangBarButton(this, GUID_LBI_SETTINGS,
                                          CLangBarButton::Kind::SettingsMenu);
    pLangBarItemMgr->AddItem(pModeIconButton_);
    pLangBarItemMgr->AddItem(pSwitchLangButton_);
    pLangBarItemMgr->AddItem(pFullHalfButton_);
    pLangBarItemMgr->AddItem(pSettingsButton_);
    pLangBarItemMgr->Release();
  }

  ITfCompartmentMgr* pCompMgr = nullptr;
  if (SUCCEEDED(
          ptim_->QueryInterface(IID_ITfCompartmentMgr, (void**)&pCompMgr))) {
    ITfCompartment* pComp = nullptr;
    if (SUCCEEDED(pCompMgr->GetCompartment(GUID_COMPARTMENT_KEYBOARD_OPENCLOSE,
                                           &pComp))) {
      VARIANT var;
      var.vt = VT_I4;
      var.lVal = 1;
      pComp->SetValue(tid_, &var);
      pComp->Release();
      LogMessage("Keyboard compartment set to OPEN");
    }
    pCompMgr->Release();
  }

  if (SUCCEEDED(ptim_->QueryInterface(IID_ITfUIElementMgr,
                                      (void**)&pUIElementMgr_))) {
    pCandidateUIElement_ = new CCandidateListUIElement(this);
    pReadingUIElement_ = new CReadingInformationUIElement(this);
    // LogMessage("ITfUIElementMgr successfully acquired.");
  } else {
    // LogMessage("Failed to acquire ITfUIElementMgr.");
  }

  // LogMessage("McBopomofoTIP::ActivateEx succeeded");
  return S_OK;
}

STDAPI McBopomofoTIP::Deactivate() {
  shiftKeyState_.reset();
  // LogMessage("McBopomofoTIP::Deactivate called");

  if (pUIElementMgr_) {
    if (pCandidateUIElement_) {
      if (dwCandidateUIElementId_ != 0) {
        pUIElementMgr_->EndUIElement(dwCandidateUIElementId_);
        dwCandidateUIElementId_ = 0;
      }
      pCandidateUIElement_->ClearTip();
      pCandidateUIElement_->Release();
      pCandidateUIElement_ = nullptr;
    }
    if (pReadingUIElement_) {
      if (dwReadingUIElementId_ != 0) {
        pUIElementMgr_->EndUIElement(dwReadingUIElementId_);
        dwReadingUIElementId_ = 0;
      }
      pReadingUIElement_->ClearTip();
      pReadingUIElement_->Release();
      pReadingUIElement_ = nullptr;
    }
    pUIElementMgr_->Release();
    pUIElementMgr_ = nullptr;
  }

  if (pModeIconButton_ || pSwitchLangButton_ || pFullHalfButton_ ||
      pSettingsButton_) {
    ITfLangBarItemMgr* pLangBarItemMgr = nullptr;
    if (SUCCEEDED(ptim_->QueryInterface(IID_ITfLangBarItemMgr,
                                        (void**)&pLangBarItemMgr))) {
      if (pModeIconButton_) {
        pLangBarItemMgr->RemoveItem(pModeIconButton_);
      }
      if (pSwitchLangButton_) {
        pLangBarItemMgr->RemoveItem(pSwitchLangButton_);
      }
      if (pFullHalfButton_) {
        pLangBarItemMgr->RemoveItem(pFullHalfButton_);
      }
      if (pSettingsButton_) {
        pLangBarItemMgr->RemoveItem(pSettingsButton_);
      }
      pLangBarItemMgr->Release();
    }
    if (pModeIconButton_) {
      pModeIconButton_->Release();
      pModeIconButton_ = nullptr;
    }
    if (pSwitchLangButton_) {
      pSwitchLangButton_->Release();
      pSwitchLangButton_ = nullptr;
    }
    if (pFullHalfButton_) {
      pFullHalfButton_->Release();
      pFullHalfButton_ = nullptr;
    }
    if (pSettingsButton_) {
      pSettingsButton_->Release();
      pSettingsButton_ = nullptr;
    }
  }

  uninitCompartmentEventSink_();
  uninitThreadFocusSink_();
  uninitThreadMgrEventSink_();
  uninitKeyEventSink_();

  if (pComposition_) {
    pComposition_->Release();
    pComposition_ = nullptr;
  }

  if (ptim_) {
    ptim_->Release();
    ptim_ = nullptr;
  }
  tid_ = TF_CLIENTID_NULL;

  return S_OK;
}

STDAPI McBopomofoTIP::OnSetFocus(BOOL fForeground) {
  shiftKeyState_.reset();
  if (isProcessDisabled_()) {
    return S_OK;
  }
  if (!fForeground) {
    resetServerState_();
  }
  return S_OK;
}

STDAPI McBopomofoTIP::OnTestKeyDown(ITfContext* pic, WPARAM wParam,
                                    LPARAM lParam, BOOL* pfEaten) {
  UNREFERENCED_PARAMETER(lParam);
  if (pfEaten == nullptr) {
    return E_INVALIDARG;
  }
  *pfEaten = FALSE;
  KeyEventDiagnostic diagnostic("test-down", wParam, pic, pfEaten);
  if (isProcessDisabled_()) {
    shiftKeyState_.reset();
    *pfEaten = FALSE;
    return S_OK;
  }

  BYTE keyboardState[256];
  GetKeyboardState(keyboardState);

  const bool shiftKey = IsShiftKey(wParam);
  if (shiftKeyState_.testKeyDown(
          shiftKey, IsOtherModifierPressed(keyboardState),
          shiftKey && shouldToggleOpenCloseWithShift_())) {
    *pfEaten = TRUE;
    return S_OK;
  }

  if (!IsOpen()) {
    *pfEaten = FALSE;
    return S_OK;
  }

  if (IsStandaloneModifierKey(wParam)) {
    *pfEaten = FALSE;
    return S_OK;
  }

  // If we have active composing buffer or candidates, let server handle all
  // keys
  if (!lastState_.composingBuffer.empty() || !lastState_.candidates.empty()) {
    *pfEaten = TRUE;
    return S_OK;
  }

  // If the composition buffer is empty, do not swallow the keys that the server
  // would decline, allowing them to pass through to the host application.
  if (IsHostEditingKey(wParam) || IsNumberPadKey(wParam) ||
      wParam == VK_SPACE) {
    *pfEaten = FALSE;
    return S_OK;
  }

  if (IsServerHandledShortcutKey(wParam, keyboardState)) {
    *pfEaten = TRUE;
    return S_OK;
  }

  // Let the IME see ordinary keys even if they do not map to printable ASCII
  // through the current keyboard layout. Otherwise TSF can skip OnKeyDown and
  // the host application receives the raw key directly.
  if (IsCtrlPressed(keyboardState) || IsAltPressed(keyboardState)) {
    *pfEaten = FALSE;
    return S_OK;
  }

  *pfEaten = TRUE;

  return S_OK;
}

//
STDAPI McBopomofoTIP::OnKeyDown(ITfContext* pic, WPARAM wParam, LPARAM lParam,
                                BOOL* pfEaten) {
  if (pfEaten == nullptr) {
    return E_INVALIDARG;
  }
  *pfEaten = FALSE;
  KeyEventDiagnostic diagnostic("key-down", wParam, pic, pfEaten);
  if (isProcessDisabled_()) {
    *pfEaten = FALSE;
    return S_OK;
  }

  BYTE keyboardState[256];
  GetKeyboardState(keyboardState);

  if (handleStandaloneShiftKeyDown_(wParam, keyboardState)) {
    *pfEaten = TRUE;
    return S_OK;
  }

  if (!IsOpen()) {
    *pfEaten = FALSE;
    return S_OK;
  }

  BOOL eaten = FALSE;
  OnTestKeyDown(pic, wParam, lParam, &eaten);

  if (!eaten) {
    *pfEaten = FALSE;
    return S_OK;
  }

  McBopomofo::IPC::KeyEventPayload req;
  req.clientId = serverClientId_;
  HWND contextHwnd = GetContextWindow(pic);
  req.vk = (unsigned int)wParam;
  req.shift = IsShiftPressed(keyboardState);
  req.ctrl = IsCtrlPressed(keyboardState);
  RECT keyLayout = {0};
  if (GetKeyDownLayout(pic, tid_, &keyLayout)) {
    req.hasCoords = true;
    req.ownerHwnd =
        static_cast<uint64_t>(reinterpret_cast<uintptr_t>(contextHwnd));
    req.anchorLeft = static_cast<int>(keyLayout.left);
    req.anchorTop = static_cast<int>(keyLayout.top);
    req.anchorRight = static_cast<int>(keyLayout.right);
    req.anchorBottom = static_cast<int>(keyLayout.bottom);
  }

  GetKeyboardState(keyboardState);
  WCHAR chars[2] = {0};
  if (ToUnicode((UINT)wParam, (lParam >> 16) & 0xFF, keyboardState, chars, 2,
                0) == 1) {
    req.ascii = (chars[0] >= 32 && chars[0] <= 126) ? chars[0] : 0;
  } else {
    req.ascii = 0;
  }

  McBopomofo::IPC::NamedPipeClient pipe(McBopomofo::IPC::PIPE_NAME);
  std::string response;

  std::string payload = McBopomofo::IPC::SerializeKeyEvent(req);
  // LogMessage("Sending IPC request: %s", payload.c_str());

  if (pipe.Call(payload, response)) {
    // LogMessage("Received IPC response: %s", response.c_str());
    const auto previousState = lastState_;
    if (McBopomofo::IPC::DeserializeStateUpdate(response, lastState_)) {
      const bool hasCommit = !lastState_.commitString.empty();
      LogDiagnostic("state consumed=%d commitLength=%zu composingLength=%zu asciiAvailable=%d",
                    lastState_.consumed, lastState_.commitString.size(),
                    lastState_.composingBuffer.size(), req.ascii != 0);
      *pfEaten = (lastState_.consumed || hasCommit) ? TRUE : FALSE;
      // LogMessage(
      //     "State deserialized. Consumed: %d, CommitStr: '%s', CompStr: '%s'",
      //     lastState_.consumed, lastState_.commitString.c_str(),
      //     lastState_.composingBuffer.c_str());

      if (McBopomofo::TSF::ShouldCommitNativeAscii(
              previousState, lastState_, req.ascii,
              IsOtherModifierPressed(keyboardState),
              pComposition_ != nullptr)) {
        auto literalState = lastState_;
        literalState.consumed = true;
        literalState.commitString.push_back(static_cast<char>(req.ascii));
        const bool written = applyStateToContext_(pic, literalState, "native-ascii ");
        *pfEaten = written ? TRUE : FALSE;
        LogDiagnostic("native-ascii written=%d", written);
      } else if (lastState_.consumed || hasCommit) {
        applyStateToContext_(pic, lastState_, "");
      }
    } else {
      LogDiagnostic("key-down IPC response invalid");
      // LogMessage("Failed to deserialize state update");
      *pfEaten = FALSE;
    }
  } else {
    LogDiagnostic("key-down IPC request failed");
    // LogMessage("IPC Call failed");
    *pfEaten = FALSE;
  }

  return S_OK;
}

STDAPI McBopomofoTIP::OnTestKeyUp(ITfContext* pic, WPARAM wParam, LPARAM lParam,
                                  BOOL* pfEaten) {
  UNREFERENCED_PARAMETER(lParam);
  if (pfEaten == nullptr) {
    return E_INVALIDARG;
  }
  *pfEaten = FALSE;
  KeyEventDiagnostic diagnostic("test-up", wParam, pic, pfEaten);
  if (isProcessDisabled_()) {
    shiftKeyState_.reset();
    return S_OK;
  }
  BYTE keyboardState[256];
  GetKeyboardState(keyboardState);
  const bool shiftKey = IsShiftKey(wParam);
  *pfEaten = shiftKeyState_.testKeyUp(
                 shiftKey,
                 IsOtherModifierPressed(keyboardState),
                 shiftKey && shouldToggleOpenCloseWithShift_())
                 ? TRUE
                 : FALSE;
  return S_OK;
}

STDAPI McBopomofoTIP::OnKeyUp(ITfContext* pic, WPARAM wParam, LPARAM lParam,
                              BOOL* pfEaten) {
  UNREFERENCED_PARAMETER(lParam);
  if (pfEaten == nullptr) {
    return E_INVALIDARG;
  }
  *pfEaten = FALSE;
  KeyEventDiagnostic diagnostic("key-up", wParam, pic, pfEaten);
  if (isProcessDisabled_()) {
    shiftKeyState_.reset();
    *pfEaten = FALSE;
    return S_OK;
  }

  BYTE keyboardState[256];
  GetKeyboardState(keyboardState);
  if (handleStandaloneShiftKeyUp_(wParam, keyboardState)) {
    *pfEaten = TRUE;
    return S_OK;
  }

  *pfEaten = FALSE;
  return S_OK;
}

STDAPI McBopomofoTIP::OnPreservedKey(ITfContext* pic, REFGUID rguid,
                                     BOOL* pfEaten) {
  UNREFERENCED_PARAMETER(pic);
  if (pfEaten == nullptr) {
    return E_INVALIDARG;
  }

  *pfEaten = FALSE;
  if (!IsEqualGUID(rguid, kShiftTogglePreservedKey) || isProcessDisabled_()) {
    return S_OK;
  }
  BYTE keyboardState[256] = {};
  GetKeyboardState(keyboardState);
  *pfEaten = handleStandaloneShiftKeyUp_(VK_SHIFT, keyboardState) ? TRUE : FALSE;
  LogDiagnostic("preserved-shift eaten=%d", *pfEaten);
  return S_OK;
}

STDAPI McBopomofoTIP::OnChange(REFGUID rguid) {
  if (!IsEqualGUID(rguid, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE)) {
    return S_OK;
  }

  const bool isOpen = IsOpen();
  // LogMessage("GUID_COMPARTMENT_KEYBOARD_OPENCLOSE changed: %s",
  //            isOpen ? "OPEN" : "CLOSED");
  if (!isOpen) {
    resetServerState_();
  }

  RefreshLangBar();
  return S_OK;
}

STDAPI McBopomofoTIP::OnCompositionTerminated(TfEditCookie ecWrite,
                                              ITfComposition* pComposition) {
  if (pComposition_ != pComposition) {
    return S_OK;
  }

  // Changing the text can make the host call back into here, so give up the
  // composition first and release our reference only once.
  ITfContext* pContext = compositionContext_();
  pComposition_ = nullptr;

  // The reset replaces lastState_, so remember what the composition shows.
  const std::string shownText = lastState_.composingBuffer;
  auto state = requestServerReset_();

  // The host keeps the shown text, which may be only a placeholder. Text that
  // already matches is left alone, as the host may have taken it.
  const bool replaced = state && state->commitString != shownText;
  const HRESULT hr =
      replaced ? SetCompositionText(pComposition, ecWrite, state->commitString)
               : S_OK;
  LogDiagnostic(
      "composition-terminated shownLength=%zu replaced=%d result=0x%08X",
      shownText.size(), replaced, static_cast<unsigned int>(hr));

  if (pContext) {
    if (state) {
      closeStateUi_(pContext, ecWrite, *state);
    }
    pContext->Release();
  }
  pComposition->Release();
  return S_OK;
}

void McBopomofoTIP::closeStateUi_(ITfContext* context, TfEditCookie ec,
                                  McBopomofo::IPC::StateUpdatePayload state) {
  // The caller already holds an edit cookie, so no edit session is requested.
  state.commitString.clear();
  CStateEditSession* pEditSession = new CStateEditSession(context, this, state);
  pEditSession->DoEditSession(ec);
  pEditSession->Release();
}

#include "DisplayAttributeInfo.h"

STDAPI McBopomofoTIP::EnumDisplayAttributeInfo(
    IEnumTfDisplayAttributeInfo** ppEnum) {
  if (ppEnum == nullptr) return E_INVALIDARG;
  *ppEnum = new CEnumDisplayAttributeInfo();
  return (*ppEnum != nullptr) ? S_OK : E_OUTOFMEMORY;
}

STDAPI McBopomofoTIP::GetDisplayAttributeInfo(
    REFGUID guidInfo, ITfDisplayAttributeInfo** ppInfo) {
  if (ppInfo == nullptr) return E_INVALIDARG;
  *ppInfo = nullptr;

  if (IsEqualGUID(guidInfo, c_guidDisplayAttributeInput)) {
    TF_DISPLAYATTRIBUTE da;
    ZeroMemory(&da, sizeof(da));
    da.lsStyle = TF_LS_DOT;
    da.crLine.type = TF_CT_SYSCOLOR;
    da.crLine.nIndex = COLOR_WINDOWTEXT;
    *ppInfo = new CDisplayAttributeInfo(c_guidDisplayAttributeInput, da,
                                        L"Win-McBopomofo Input");
  } else if (IsEqualGUID(guidInfo, c_guidDisplayAttributeMarked)) {
    TF_DISPLAYATTRIBUTE da;
    ZeroMemory(&da, sizeof(da));
    da.lsStyle = TF_LS_SOLID;
    da.crText.type = TF_CT_SYSCOLOR;
    da.crText.nIndex = COLOR_HIGHLIGHTTEXT;
    da.crBk.type = TF_CT_SYSCOLOR;
    da.crBk.nIndex = COLOR_HIGHLIGHT;
    *ppInfo = new CDisplayAttributeInfo(c_guidDisplayAttributeMarked, da,
                                        L"Win-McBopomofo Marked");
  }

  return (*ppInfo != nullptr) ? S_OK : E_INVALIDARG;
}

STDAPI McBopomofoTIP::OnInitDocumentMgr(ITfDocumentMgr* pDocMgr) {
  UNREFERENCED_PARAMETER(pDocMgr);
  return S_OK;
}

STDAPI McBopomofoTIP::OnUninitDocumentMgr(ITfDocumentMgr* pDocMgr) {
  UNREFERENCED_PARAMETER(pDocMgr);
  return S_OK;
}

STDAPI McBopomofoTIP::OnSetFocus(ITfDocumentMgr* pDocMgrFocus,
                                 ITfDocumentMgr* pDocMgrPrevFocus) {
  UNREFERENCED_PARAMETER(pDocMgrPrevFocus);
  shiftKeyState_.reset();
  if (pDocMgrFocus == nullptr) {
    resetServerState_();
  }
  return S_OK;
}

STDAPI McBopomofoTIP::OnPushContext(ITfContext* pic) {
  UNREFERENCED_PARAMETER(pic);
  return S_OK;
}

STDAPI McBopomofoTIP::OnPopContext(ITfContext* pic) {
  UNREFERENCED_PARAMETER(pic);
  return S_OK;
}

STDAPI McBopomofoTIP::OnSetThreadFocus() {
  shiftKeyState_.reset();
  return S_OK;
}

STDAPI McBopomofoTIP::OnKillThreadFocus() {
  shiftKeyState_.reset();
  resetServerState_();
  return S_OK;
}

bool McBopomofoTIP::IsOpen() {
  DWORD value = 1;
  if (ReadDWORDCompartmentValue(ptim_, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE,
                                &value)) {
    return value != 0;
  }
  return true;
}

bool McBopomofoTIP::applyStateToContext_(
    ITfContext* context, const McBopomofo::IPC::StateUpdatePayload& state,
    const char* logPrefix) {
  UNREFERENCED_PARAMETER(logPrefix);
  if (!context) {
    // LogMessage("%sRequestEditSession skipped: null context", logPrefix);
    return false;
  }

  CStateEditSession* pEditSession = new CStateEditSession(context, this, state);
  HRESULT hr = E_FAIL;
  HRESULT requestResult = context->RequestEditSession(
      tid_, pEditSession, TF_ES_SYNC | TF_ES_READWRITE, &hr);
  LogDiagnostic("edit-request request=0x%08X session=0x%08X commitLength=%zu composingLength=%zu",
                static_cast<unsigned int>(requestResult),
                static_cast<unsigned int>(hr), state.commitString.size(),
                state.composingBuffer.size());
  // LogMessage("%sRequestEditSession returned: 0x%08X", logPrefix, hr);
  const bool commitTextWritten = pEditSession->CommitTextWritten();
  pEditSession->Release();
  return commitTextWritten;
}

void McBopomofoTIP::resetServerState_() {
  LogDiagnostic("reset-state composition=%d", pComposition_ != nullptr);
  auto state = requestServerReset_();
  if (!state) {
    return;
  }

  ITfContext* pContext = compositionContext_();
  if (!pContext) {
    // There is nothing to write into: the edit session only closes the
    // candidate list and the tooltip.
    state->commitString.clear();
    GetFocusedContext(ptim_, &pContext);
  }
  if (pContext) {
    applyStateToContext_(pContext, *state, "Reset ");
    pContext->Release();
  }
}

std::optional<McBopomofo::IPC::StateUpdatePayload>
McBopomofoTIP::requestServerReset_() {
  McBopomofo::IPC::NamedPipeClient pipe(McBopomofo::IPC::PIPE_NAME);
  std::string response;
  McBopomofo::IPC::StateUpdatePayload state;
  if (!pipe.Call(McBopomofo::IPC::SerializeReset({serverClientId_}),
                 response) ||
      !McBopomofo::IPC::DeserializeStateUpdate(response, state)) {
    return std::nullopt;
  }
  lastState_ = state;
  return state;
}

ITfContext* McBopomofoTIP::compositionContext_() const {
  ITfContext* context = nullptr;
  ITfRange* range = nullptr;
  if (pComposition_ && SUCCEEDED(pComposition_->GetRange(&range))) {
    range->GetContext(&context);
    range->Release();
  }
  return context;
}

void McBopomofoTIP::RefreshLangBar() {
  if (pModeIconButton_) {
    // LogMessage("Refreshing mode icon button");
    pModeIconButton_->Update();
  }
  if (pSwitchLangButton_) {
    // LogMessage("Refreshing switch lang button");
    pSwitchLangButton_->Update();
  }
  if (pFullHalfButton_) {
    // LogMessage("Refreshing full/half punctuation button");
    pFullHalfButton_->Update();
  }
  if (pSettingsButton_) {
    // LogMessage("Refreshing settings button");
    pSettingsButton_->Update();
  }
}

void McBopomofoTIP::updateProcessDisabledState_() {
  processDisabled_ = false;

  McBopomofo::IPC::ProcessDisabledQueryPayload query;
  query.processName = CurrentProcessNameUtf8();
  if (query.processName.empty()) {
    return;
  }

  McBopomofo::IPC::NamedPipeClient pipe(McBopomofo::IPC::PIPE_NAME);
  std::string response;
  if (!pipe.Call(McBopomofo::IPC::SerializeProcessDisabledQuery(query),
                 response)) {
    // LogMessage("IS_PROCESS_DISABLED IPC Call failed, fallback to enabled");
    return;
  }

  McBopomofo::IPC::ProcessDisabledResponsePayload payload;
  if (!McBopomofo::IPC::DeserializeProcessDisabledResponse(response, payload)) {
    // LogMessage("IS_PROCESS_DISABLED response deserialize failed, fallback to
    // enabled");
    return;
  }

  processDisabled_ = payload.disabled;
}

bool McBopomofoTIP::shouldToggleOpenCloseWithShift_() const {
  const ULONGLONG now = GetTickCount64();
  if (shiftSettingsRefreshTick_ != 0 &&
      now - shiftSettingsRefreshTick_ < 1000) {
    return shiftToggleEnabled_;
  }
  shiftSettingsRefreshTick_ = now;
  McBopomofo::IPC::NamedPipeClient pipe(McBopomofo::IPC::PIPE_NAME);
  std::string response;
  if (!pipe.Call(McBopomofo::IPC::SerializeGetSettings(), response)) {
    // LogMessage("GET_SETTINGS IPC Call failed, fallback to enabled");
    return shiftToggleEnabled_;
  }

  McBopomofo::IPC::ClientSettingsPayload payload;
  if (!McBopomofo::IPC::DeserializeClientSettings(response, payload)) {
    // LogMessage("GET_SETTINGS response deserialize failed, fallback to
    // enabled");
    return shiftToggleEnabled_;
  }

  shiftToggleEnabled_ = payload.shiftToggleOpenClose;
  return shiftToggleEnabled_;
}

McBopomofo::IPC::LanguageBarSettingsPayload
McBopomofoTIP::LanguageBarSettings() {
  if (languageBarSettingsTick_ != 0 &&
      GetTickCount64() - languageBarSettingsTick_ < 1000) {
    return languageBarSettings_;
  }
  return FetchLanguageBarSettings();
}

McBopomofo::IPC::LanguageBarSettingsPayload
McBopomofoTIP::FetchLanguageBarSettings() {
  requestLanguageBarSettings_(
      McBopomofo::IPC::SerializeGetLanguageBarSettings());
  return languageBarSettings_;
}

void McBopomofoTIP::ToggleSetting(McBopomofo::IPC::ToggledSetting setting) {
  requestLanguageBarSettings_(
      McBopomofo::IPC::SerializeToggleSetting({setting}));
  RefreshLangBar();
}

// A failed request keeps the last values, and counts as asked so that a missing
// server is not asked in a loop.
void McBopomofoTIP::requestLanguageBarSettings_(const std::string& request) {
  languageBarSettingsTick_ = GetTickCount64();
  McBopomofo::IPC::NamedPipeClient pipe(McBopomofo::IPC::PIPE_NAME);
  std::string response;
  McBopomofo::IPC::LanguageBarSettingsPayload payload;
  if (pipe.Call(request, response) &&
      McBopomofo::IPC::DeserializeLanguageBarSettings(response, payload)) {
    languageBarSettings_ = payload;
  }
}

bool McBopomofoTIP::handleStandaloneShiftKeyDown_(
    WPARAM wParam, const BYTE keyboardState[256]) {
  const bool shiftKey = IsShiftKey(wParam);
  return shiftKeyState_.keyDown(
      shiftKey, IsOtherModifierPressed(keyboardState),
      shiftKey && shouldToggleOpenCloseWithShift_());
}

bool McBopomofoTIP::handleStandaloneShiftKeyUp_(WPARAM wParam,
                                                const BYTE keyboardState[256]) {
  const bool shiftKey = IsShiftKey(wParam);
  const bool shouldToggle = shiftKeyState_.keyUp(
      shiftKey, IsOtherModifierPressed(keyboardState),
      shiftKey && shouldToggleOpenCloseWithShift_());
  if (!shouldToggle) {
    return false;
  }

  ToggleOpenClose();
  return true;
}

void McBopomofoTIP::ToggleOpenClose() {
  if (ptim_) {
    bool currentOpen = IsOpen();
    // LogMessage("ToggleOpenClose: current state = %s, toggling to %s",
    //            currentOpen ? "OPEN" : "CLOSED",
    //            currentOpen ? "CLOSED" : "OPEN");

    ITfCompartmentMgr* pCompMgr = nullptr;
    if (SUCCEEDED(
            ptim_->QueryInterface(IID_ITfCompartmentMgr, (void**)&pCompMgr))) {
      ITfCompartment* pComp = nullptr;
      if (SUCCEEDED(pCompMgr->GetCompartment(
              GUID_COMPARTMENT_KEYBOARD_OPENCLOSE, &pComp))) {
        VARIANT var;
        var.vt = VT_I4;
        var.lVal = currentOpen ? 0 : 1;
        HRESULT result = pComp->SetValue(tid_, &var);
        LogDiagnostic("toggle openBefore=%d requestedOpen=%ld result=0x%08X openAfter=%d",
                      currentOpen, var.lVal, static_cast<unsigned int>(result),
                      IsOpen());
        pComp->Release();

        // LogMessage("Compartment value set to: %d", var.lVal);
        RefreshLangBar();
      }
      pCompMgr->Release();
    }
  }
}
