// Pins what the shipped dictionaries in data/ answer through the public API, so
// that the answers can be compared across a reimplementation of the engine.

#include <gtest/gtest.h>

#include <string>
#include <utility>
#include <vector>

#include "McBopomofoLM.h"
#include "VariantAnnotator.h"

namespace McBopomofo {
namespace {

std::string DataPath(const char* name) {
  return std::string(WINMCBOPOMOFO_DATA_DIR) + "/" + name;
}

using Unigrams = std::vector<std::pair<std::string, double>>;

Unigrams Lookup(McBopomofoLM& lm, const std::string& reading) {
  Unigrams result;
  for (const auto& unigram : lm.getUnigrams(reading)) {
    result.emplace_back(unigram.value(), unigram.score());
  }
  return result;
}

TEST(DictionaryDataTest, ReadingsReturnUnigramsInFileOrder) {
  McBopomofoLM lm;
  lm.loadLanguageModel(DataPath("data.txt").c_str());
  const std::pair<const char*, Unigrams> cases[] = {
      {"_ctrl_punctuation_!", {{"！", 0.0}}},  // first key of the file
      {"ㄩㄥˋ-ㄩˊ", {{"用於", -4.59301236}}},  // last key of the file
      {"_punctuation_<", {{"，", 0.0}}},
      {"ㄇㄚ",
       {{"嗎", -3.67832263},
        {"媽", -3.82755052},
        {"嬤", -5.25276731},
        {"嬷", -7.30198534},
        {"㕰", -7.90404533}}},
      // A key that is also the prefix of a longer key.
      {"ㄅㄧㄥ-ㄑㄧˊ", {{"兵棋", -6.87062157}, {"冰期", -7.17165157}}},
      // Only the prefix of longer keys.
      {"ㄅㄚ-ㄅㄟˋ", {}},
      {"ㄚ-ㄚ-ㄚ-ㄚ", {}},
  };
  for (const auto& [reading, expected] : cases) {
    EXPECT_EQ(Lookup(lm, reading), expected) << reading;
    EXPECT_EQ(lm.hasUnigrams(reading), !expected.empty()) << reading;
  }
  EXPECT_EQ(lm.getUnigrams("_punctuation_list").size(), 217u);

  lm.loadLanguageModel(DataPath("data-plain-bpmf.txt").c_str());
  EXPECT_EQ(
      Lookup(lm, "ㄇㄚ"),
      (Unigrams{
          {"媽", 0.0}, {"嗎", 0.0}, {"嬤", 0.0}, {"㕰", 0.0}, {"嬷", 0.0}}));
}

TEST(DictionaryDataTest, ReadingOfAValueIsItsHighestScoredOne) {
  McBopomofoLM lm;
  lm.loadLanguageModel(DataPath("data.txt").c_str());
  const std::pair<const char*, const char*> cases[] = {
      {"中", "ㄓㄨㄥ"}, {"的", "ㄉㄜ˙"},    {"行", "ㄒㄧㄥˊ"},
      {"龘", "ㄊㄚˋ"},  {"不存在的詞", ""},
  };
  for (const auto& [value, reading] : cases) {
    EXPECT_EQ(lm.getReading(value), reading) << value;
  }
}

TEST(DictionaryDataTest, AssociatedPhrasesAreRankedByScore) {
  McBopomofoLM lm;
  lm.loadAssociatedPhrasesV2(DataPath("associated-phrases-v2.txt").c_str());
  struct Case {
    const char* prefix;
    std::vector<std::string> readings;
    size_t count;
    std::vector<std::pair<std::string, std::string>> first;
  };
  const Case cases[] = {
      {"麻",
       {},
       60,
       {{"麻煩", "ㄇㄚˊ-ㄈㄢˊ"},
        {"麻省理工學院", "ㄇㄚˊ-ㄕㄥˇ-ㄌㄧˇ-ㄍㄨㄥ-ㄒㄩㄝˊ-ㄩㄢˋ"},
        {"麻省理工", "ㄇㄚˊ-ㄕㄥˇ-ㄌㄧˇ-ㄍㄨㄥ"}}},
      {"中",
       {"ㄓㄨㄥˋ"},
       29,
       {{"中毒", "ㄓㄨㄥˋ-ㄉㄨˊ"},
        {"中風", "ㄓㄨㄥˋ-ㄈㄥ"},
        {"中規中矩", "ㄓㄨㄥˋ-ㄍㄨㄟ-ㄓㄨㄥˋ-ㄐㄩˇ"}}},
      {"中國",
       {"ㄓㄨㄥ", "ㄍㄨㄛˊ"},
       6,
       {{"中國大陸", "ㄓㄨㄥ-ㄍㄨㄛˊ-ㄉㄚˋ-ㄌㄨˋ"},
        {"中國人", "ㄓㄨㄥ-ㄍㄨㄛˊ-ㄖㄣˊ"}}},
  };
  for (const auto& c : cases) {
    const auto phrases = lm.findAssociatedPhrasesV2(c.prefix, c.readings);
    ASSERT_EQ(phrases.size(), c.count) << c.prefix;
    for (size_t i = 0; i < c.first.size(); ++i) {
      EXPECT_EQ(phrases[i].value, c.first[i].first) << c.prefix;
      EXPECT_EQ(phrases[i].combinedReading(), c.first[i].second) << c.prefix;
    }
  }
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

  const auto combined =
      annotator.annotate({"銀", "行", "行"}, {"ㄧㄣˊ", "ㄏㄤˊ", "ㄍㄜˋ"});
  EXPECT_EQ(combined.annotatedString, "銀行\U000E01E1行\U000E01E0\uF156");
  EXPECT_TRUE(combined.hasVariantSelectors);
  EXPECT_TRUE(combined.hasPUACodePoints);
  EXPECT_EQ(combined.accumulatedStringLength,
            (std::vector<size_t>{0, 3, 10, 20}));
}

}  // namespace
}  // namespace McBopomofo
