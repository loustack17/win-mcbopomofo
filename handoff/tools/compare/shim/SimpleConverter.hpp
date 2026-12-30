#pragma once
#include <string>
namespace opencc { class SimpleConverter { public: explicit SimpleConverter(const std::string&); std::string Convert(const std::string&) const; }; }
