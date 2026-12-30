// Checks what the shipped dictionaries in data/ answer.

#include <gtest/gtest.h>

#include <string>

#include "VariantAnnotator.h"

namespace McBopomofo {
namespace {

std::string DataPath(const char* name) {
  return std::string(WINMCBOPOMOFO_DATA_DIR) + "/" + name;
}

TEST(DictionaryDataTest, VariantAnnotations) {
  VariantAnnotator annotator;
  ASSERT_TRUE(annotator.loadVariantsFile(DataPath("bpmfvs-variants.txt")));
  ASSERT_TRUE(annotator.loadPUAFile(DataPath("bpmfvs-pua.txt")));

  struct Case {
    const char* value;
    const char* reading;
    const char* expected;
    bool selector;
    bool pua;
  };
  const Case cases[] = {
      {"行", "ㄒㄧㄥˊ", "行", false, false},  // default reading
      {"行", "ㄏㄤˊ", "行\U000E01E1", true, false},
      {"行", "ㄍㄜˋ", "行\U000E01E0\uF156", true, true},
      {"行", "ㄅㄧㄤˋ", "行\U000E01E0", true, false},  // no such block
      {"A", "ㄍㄜˋ", "A", false, false},
      {"，", "_punctuation_<", "，", false, false},
  };
  for (const auto& c : cases) {
    const auto result = annotator.annotateSingleCharacter(c.value, c.reading);
    EXPECT_EQ(result.annotatedString, c.expected) << c.value << c.reading;
    EXPECT_EQ(result.hasVariantSelectors, c.selector) << c.value << c.reading;
    EXPECT_EQ(result.hasPUACodePoints, c.pua) << c.value << c.reading;
  }
}

}  // namespace
}  // namespace McBopomofo
