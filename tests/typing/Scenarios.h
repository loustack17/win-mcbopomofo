#pragma once

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "Editors.h"

namespace typing_test {

struct Scenario {
  std::string name;
  std::function<void()> run;
};

std::vector<Scenario> AllScenarios();

}  // namespace typing_test
