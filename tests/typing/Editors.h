#pragma once

#include <windows.h>

#include <memory>
#include <string>
#include <string_view>

#include "Desktop.h"

namespace typing_test {

// A place that text is typed into.
class Editor {
 public:
  virtual ~Editor() = default;

  virtual void Focus() = 0;
  virtual void Type(std::string_view script) = 0;
  virtual std::wstring Text() = 0;
  // Whether Text() includes what is being composed.
  virtual bool ShowsComposition() const = 0;

  void Expect(std::wstring_view expected, std::string_view what = "text");
  void ExpectComposing(std::wstring_view expected);
};

// A window of this thread holding edit controls of one class.
class Window {
 public:
  explicit Window(const wchar_t* editClass);
  ~Window();
  Window(const Window&) = delete;
  Window& operator=(const Window&) = delete;

  std::unique_ptr<Editor> AddEditor();

 private:
  const wchar_t* editClass_;
  HWND frame_;
  int editors_ = 0;
};

std::unique_ptr<Editor> OpenNotepad(const std::wstring& path);
std::unique_ptr<Editor> OpenBrowser(const std::wstring& path);

// Empty when neither Edge nor Chrome is installed.
std::wstring BrowserPath();

}  // namespace typing_test
