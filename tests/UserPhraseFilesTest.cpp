// User-edited files as McBopomofoLM reads them from disk. The in-memory parsing
// rules are covered by the engine tests.

#include <gtest/gtest.h>

#ifdef _WIN32
#include <windows.h>
#endif

#include <filesystem>
#include <fstream>
#include <string>
#include <utility>
#include <vector>

#include "McBopomofoLM.h"

namespace McBopomofo {
namespace {

using IssueType = McBopomofoLM::IssueType;
using FileType = McBopomofoLM::UserFileType;

class UserPhraseFilesTest : public ::testing::Test {
 protected:
  void SetUp() override {
    directory_ =
        std::filesystem::temp_directory_path() /
        (std::string("McBopomofo-") +
         ::testing::UnitTest::GetInstance()->current_test_info()->name());
    std::filesystem::remove_all(directory_);
    std::filesystem::create_directories(directory_);
  }

  void TearDown() override {
    std::error_code ignored;
    std::filesystem::remove_all(directory_, ignored);
  }

  // Returns the UTF-8 path that the engine expects.
  std::string Write(const std::string& name, const std::string& content) {
    const auto path = directory_ / std::filesystem::u8path(name);
    std::ofstream(path, std::ios::binary) << content;
    return path.u8string();
  }

  std::filesystem::path directory_;
};

std::vector<std::string> Values(McBopomofoLM& lm, const std::string& reading) {
  std::vector<std::string> values;
  for (const auto& unigram : lm.getUnigrams(reading)) {
    values.push_back(unigram.value());
  }
  return values;
}

using Issues = std::vector<std::pair<IssueType, size_t>>;

Issues IssuesOf(const McBopomofoLM& lm) {
  Issues issues;
  for (const auto& issue : lm.getUserFileIssues()) {
    issues.emplace_back(issue.issueType, issue.lineNumber);
  }
  return issues;
}

TEST_F(UserPhraseFilesTest, UserPhraseFileFormats) {
  using namespace std::string_literals;
  struct Case {
    const char* name;
    std::string content;
    std::string reading;
    std::vector<std::string> values;
    Issues issues;
  };
  const Case cases[] = {
      {"plain.txt",
       "詞 ㄅ-ㄆ\n語 ㄅ-ㄆ\n詞 ㄅ-ㄆ\n",
       "ㄅ-ㄆ",
       {"詞", "語"},
       {}},
      {"使用者詞彙.txt", "詞 ㄅ-ㄆ\n", "ㄅ-ㄆ", {"詞"}, {}},
      {"comment.txt", "# 詞 ㄅ-ㄆ\n  # 語 ㄅ-ㄆ\n", "ㄅ-ㄆ", {}, {}},
      // There are no trailing comments: the last column is the reading.
      {"trailing.txt", "詞 ㄅ-ㄆ # note\n", "note", {"詞 ㄅ-ㄆ #"}, {}},
      {"crlf.txt",
       "# c\r\n詞 ㄅ-ㄆ\r\n語 ㄅ-ㄆ\r\n",
       "ㄅ-ㄆ",
       {"詞", "語"},
       {}},
      {"tabs.txt",
       "\t詞\tㄅ-ㄆ\t\n語 \t ㄅ-ㄆ \t \n",
       "ㄅ-ㄆ",
       {"詞", "語"},
       {}},
      {"no-final-newline.txt", "詞 ㄅ-ㄆ", "ㄅ-ㄆ", {"詞"}, {}},
      {"empty.txt", "", "ㄅ-ㄆ", {}, {}},
      // A byte order mark is not skipped: it becomes part of the first word.
      {"bom.txt", "\xEF\xBB\xBF詞 ㄅ-ㄆ\n", "ㄅ-ㄆ", {"\xEF\xBB\xBF詞"}, {}},
      {"bom-comment.txt",
       "\xEF\xBB\xBF# 詞 說明\n",
       "說明",
       {"\xEF\xBB\xBF# 詞"},
       {}},
      {"missing-column.txt",
       "# c\r\n\r\n詞 ㄅ-ㄆ\r\n孤\r\n\n語 ㄅ-ㄆ\nx \n",
       "ㄅ-ㄆ",
       {"詞", "語"},
       {{IssueType::MISSING_SECOND_COLUMN, 4},
        {IssueType::MISSING_SECOND_COLUMN, 7}}},
      // A NUL rejects the whole file.
      {"nul.txt",
       "詞 ㄅ-ㄆ\n語 \0ㄅ-ㄆ\n"s,
       "ㄅ-ㄆ",
       {},
       {{IssueType::NULL_CHARACTER_IN_TEXT, 2}}},
  };
  for (const auto& c : cases) {
    McBopomofoLM lm;
    lm.loadUserPhrases(Write(c.name, c.content).c_str(), nullptr);
    EXPECT_EQ(Values(lm, c.reading), c.values) << c.name;
    EXPECT_EQ(lm.hasUnigrams(c.reading), !c.values.empty()) << c.name;
    EXPECT_EQ(IssuesOf(lm), c.issues) << c.name;
  }
}

TEST_F(UserPhraseFilesTest, ExclusionsAndReplacementsApplyToUserPhrases) {
  McBopomofoLM lm;
  const auto user = Write("data.txt", "台 ㄅ-ㄆ\n行 ㄅ-ㄆ\n刪 ㄅ-ㄆ\n");
  const auto excluded = Write("exclude-phrases.txt", "刪 ㄅ-ㄆ\n孤\n");
  const auto replacement =
      Write("phrases-replacement.txt", "台 臺 灣\r\n行 列\n行 欄\n孤\n");
  lm.loadUserPhrases(user.c_str(), excluded.c_str());
  lm.loadPhraseReplacementMap(replacement.c_str());
  EXPECT_EQ(Values(lm, "ㄅ-ㄆ"), (std::vector<std::string>{"台", "行"}));

  lm.setPhraseReplacementEnabled(true);
  EXPECT_EQ(Values(lm, "ㄅ-ㄆ"), (std::vector<std::string>{"臺 灣", "列"}));

  const auto issues = lm.getUserFileIssues();
  ASSERT_EQ(issues.size(), 2u);
  EXPECT_EQ(issues[0].fileType, FileType::EXCLUDED_PHRASES);
  EXPECT_EQ(issues[0].path, std::filesystem::path(excluded));
  EXPECT_EQ(issues[0].lineNumber, 2u);
  EXPECT_EQ(issues[1].fileType, FileType::PHRASE_REPLACEMENT_MAP);
  EXPECT_EQ(issues[1].path, std::filesystem::path(replacement));
  EXPECT_EQ(issues[1].lineNumber, 4u);
}

TEST_F(UserPhraseFilesTest, ReloadingAMissingFileDropsItsPhrases) {
  McBopomofoLM lm;
  const auto user = Write("data.txt", "詞 ㄅ-ㄆ\n孤\n");
  lm.loadUserPhrases(user.c_str(), nullptr);
  ASSERT_TRUE(lm.hasUnigrams("ㄅ-ㄆ"));

  lm.loadUserPhrases((user + ".missing").c_str(), nullptr);
  EXPECT_FALSE(lm.hasUnigrams("ㄅ-ㄆ"));
  EXPECT_TRUE(lm.getUserFileIssues().empty());
}

#ifdef _WIN32
// Documents a defect that the migration is expected to fix: the loaded user
// files stay memory-mapped, so Windows refuses to replace or truncate them, and
// LanguageModelLoader cannot remove a phrase from them.
TEST_F(UserPhraseFilesTest, LoadedFilesCannotBeReplacedOnWindows) {
  McBopomofoLM lm;
  const auto user = Write("data.txt", "詞 ㄅ-ㄆ\n");
  const auto excluded = Write("exclude-phrases.txt", "語 ㄅ-ㄆ\n");
  lm.loadUserPhrases(user.c_str(), excluded.c_str());

  const auto temporary = Write("data.txt.tmp", "");
  std::error_code error;
  std::filesystem::rename(std::filesystem::u8path(temporary),
                          std::filesystem::u8path(user), error);
  EXPECT_TRUE(error) << "rename error " << error.value() << ": "
                     << error.message();

  std::ofstream truncated(std::filesystem::u8path(excluded), std::ios::trunc);
  const DWORD lastError = ::GetLastError();
  EXPECT_FALSE(truncated.is_open()) << "GetLastError " << lastError;
}
#endif

}  // namespace
}  // namespace McBopomofo
