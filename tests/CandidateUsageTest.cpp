#include <gtest/gtest.h>

#include <filesystem>
#include <fstream>
#include <memory>
#include <string>
#include <vector>

#include "CandidateUsage.h"
#include "KeyHandlerTestFixture.h"

using namespace McBopomofo;

namespace {

constexpr char kModel[] = R"(
# format org.openvanilla.mcbopomofo.sorted
ㄕˊ 時 -1.0
ㄕˋ 是 -1.0
ㄕˋ 事 -2.0
ㄕˋ 市 -3.0
ㄕˋ-ㄕˊ 事實 -1.0
ㄕˋ-ㄕˊ 適時 -2.0
)";

class CandidateUsageTest : public KeyHandlerTest {
 protected:
  void SetUp() override {
    directory_ =
        std::filesystem::temp_directory_path() / L"mcbopomofo-usage-測試";
    std::filesystem::remove_all(directory_);
    std::filesystem::create_directories(directory_);
    path_ = directory_ / "candidate-usage.txt";
    keyHandler_ = makeUsageKeyHandler();
  }

  void TearDown() override { std::filesystem::remove_all(directory_); }

  std::unique_ptr<KeyHandler> makeUsageKeyHandler() {
    auto handler = makeKeyHandler(kModel);
    handler->setCandidateUsagePath(path_);
    handler->setCandidateUsageOrderEnabled(true);
    return handler;
  }

  // Leaves the cursor at the first reading.
  void type(const std::string& keys) {
    enter(keys);
    press(Key::namedKey(Key::KeyName::HOME));
  }

  void select(const std::string& keys, const std::string& value) {
    type(keys);
    for (const auto& candidate : candidates()) {
      if (candidate.value == value) {
        keyHandler_->candidateSelected(candidate, 0,
                                       [](std::unique_ptr<InputState>) {});
        return;
      }
    }
    FAIL() << "Candidate not found: " << value;
  }

  std::filesystem::path directory_;
  std::filesystem::path path_;
};

constexpr char kShi4[] = "g4";
constexpr char kShi4Shi2[] = "g4g6";

TEST_F(CandidateUsageTest, FrequentCandidateMovesUpAfterSecondSelection) {
  type(kShi4);
  EXPECT_EQ(values(), (Values{"是", "事", "市"}));
  select(kShi4, "市");
  type(kShi4);
  EXPECT_EQ(values(), (Values{"是", "事", "市"}));
  select(kShi4, "市");
  type(kShi4);
  EXPECT_EQ(values(), (Values{"市", "是", "事"}));
}

TEST_F(CandidateUsageTest, HigherCountRanksFirst) {
  for (int i = 0; i < 2; ++i) select(kShi4, "市");
  for (int i = 0; i < 3; ++i) select(kShi4, "事");
  type(kShi4);
  EXPECT_EQ(values(), (Values{"事", "市", "是"}));
}

TEST_F(CandidateUsageTest, ReordersOnlyWithinTheSameLength) {
  for (int i = 0; i < 3; ++i) select(kShi4, "市");
  type(kShi4Shi2);
  EXPECT_EQ(values(), (Values{"事實", "適時", "市", "是", "事"}));
  for (int i = 0; i < 2; ++i) select(kShi4Shi2, "適時");
  type(kShi4Shi2);
  EXPECT_EQ(values(), (Values{"適時", "事實", "市", "是", "事"}));
}

TEST_F(CandidateUsageTest, CountsSurviveRestart) {
  for (int i = 0; i < 2; ++i) select(kShi4, "市");
  keyHandler_ = makeUsageKeyHandler();
  type(kShi4);
  EXPECT_EQ(values(), (Values{"市", "是", "事"}));
}

TEST_F(CandidateUsageTest, DisabledSettingNeitherReordersNorRecords) {
  for (int i = 0; i < 2; ++i) select(kShi4, "市");
  keyHandler_->setCandidateUsageOrderEnabled(false);
  type(kShi4);
  EXPECT_EQ(values(), (Values{"是", "事", "市"}));
  for (int i = 0; i < 3; ++i) select(kShi4, "事");
  keyHandler_->setCandidateUsageOrderEnabled(true);
  type(kShi4);
  EXPECT_EQ(values(), (Values{"市", "是", "事"}));
}

TEST_F(CandidateUsageTest, TabCyclingIsNotRecorded) {
  for (int i = 0; i < 4; ++i) {
    type(kShi4);
    press(Key::asciiKey(Key::TAB));
  }
  EXPECT_FALSE(std::filesystem::exists(path_));
}

TEST_F(CandidateUsageTest, DeletingTheFileClearsCounts) {
  for (int i = 0; i < 5; ++i) select(kShi4, "市");
  std::filesystem::remove(path_);
  select(kShi4, "事");
  type(kShi4);
  EXPECT_EQ(values(), (Values{"是", "事", "市"}));
}

TEST_F(CandidateUsageTest, MalformedLinesAreIgnored) {
  {
    std::ofstream file(path_, std::ios::binary);
    file << "garbage\n\n-\tㄕˋ\t是\n3\tㄕˋ\n9\t\t事\n2\tㄕˋ\t市\r\n";
  }
  CandidateUsage usage;
  usage.setPath(path_);
  EXPECT_EQ(usage.weight("ㄕˋ", "市"), 2u);
  EXPECT_EQ(usage.weight("ㄕˋ", "是"), 0u);
  EXPECT_EQ(usage.weight("", "事"), 0u);
}

TEST_F(CandidateUsageTest, UnwritablePathStillCountsInMemory) {
  CandidateUsage usage;
  usage.setPath(directory_ / "missing" / "candidate-usage.txt");
  usage.record("ㄕˋ", "市");
  usage.record("ㄕˋ", "市");
  EXPECT_EQ(usage.weight("ㄕˋ", "市"), 2u);
}

}  // namespace
