#include "NativeAsciiPolicy.h"

#include <gtest/gtest.h>

using McBopomofo::IPC::StateUpdatePayload;
using McBopomofo::TSF::ShouldCommitNativeAscii;

namespace {

StateUpdatePayload EmptyState() { return {}; }

}

TEST(NativeAsciiPolicyTest, AllowsDigitsAndPunctuation) {
  const auto state = EmptyState();
  EXPECT_TRUE(ShouldCommitNativeAscii(state, state, '0', false,
                                      false));
  EXPECT_TRUE(ShouldCommitNativeAscii(state, state, '.', false,
                                      false));
  EXPECT_TRUE(ShouldCommitNativeAscii(state, state, '~', false,
                                      false));
}

TEST(NativeAsciiPolicyTest, RejectsLettersSpaceAndControlCharacters) {
  const auto state = EmptyState();
  EXPECT_FALSE(ShouldCommitNativeAscii(state, state, 'a', false,
                                       false));
  EXPECT_FALSE(ShouldCommitNativeAscii(state, state, 'Z', false,
                                       false));
  EXPECT_FALSE(ShouldCommitNativeAscii(state, state, ' ', false,
                                       false));
  EXPECT_FALSE(ShouldCommitNativeAscii(state, state, '\n', false,
                                       false));
  EXPECT_FALSE(ShouldCommitNativeAscii(state, state, 0x80, false,
                                       false));
}

TEST(NativeAsciiPolicyTest, RequiresEmptyStateBeforeAndAfterServerUpdate) {
  const auto empty = EmptyState();
  auto state = EmptyState();
  state.composingBuffer = "ㄅ";
  EXPECT_FALSE(ShouldCommitNativeAscii(state, empty, '1', false,
                                       false));
  state = EmptyState();
  state.candidates = {"候選"};
  EXPECT_FALSE(ShouldCommitNativeAscii(state, empty, '1', false,
                                       false));
  state = EmptyState();
  state.composingBuffer = "ㄅ";
  EXPECT_FALSE(ShouldCommitNativeAscii(empty, state, '1', false,
                                       false));
  state = EmptyState();
  state.candidates = {"候選"};
  EXPECT_FALSE(ShouldCommitNativeAscii(empty, state, '1', false,
                                       false));
}

// The server declined the key but finished a text, which the key follows.
TEST(NativeAsciiPolicyTest, TypesDeclinedKeyAfterFinishedText) {
  const auto empty = EmptyState();
  auto after = EmptyState();
  after.commitString = "已提交";
  EXPECT_TRUE(ShouldCommitNativeAscii(empty, after, '1', false, false));
  EXPECT_TRUE(ShouldCommitNativeAscii(empty, after, '!', false, true));

  auto composing = EmptyState();
  composing.composingBuffer = "ㄅ";
  EXPECT_TRUE(ShouldCommitNativeAscii(composing, after, '1', false, true));
  auto choosing = EmptyState();
  choosing.candidates = {"候選"};
  EXPECT_TRUE(ShouldCommitNativeAscii(choosing, after, '.', false, true));

  auto consumed = after;
  consumed.consumed = true;
  EXPECT_FALSE(ShouldCommitNativeAscii(composing, consumed, '1', false, true));
  EXPECT_FALSE(ShouldCommitNativeAscii(composing, after, '1', true, true));
  auto stillComposing = after;
  stillComposing.composingBuffer = "ㄅ";
  EXPECT_FALSE(
      ShouldCommitNativeAscii(composing, stillComposing, '1', false, true));
  auto stillChoosing = after;
  stillChoosing.candidates = {"候選"};
  EXPECT_FALSE(
      ShouldCommitNativeAscii(composing, stillChoosing, '1', false, true));
  for (const unsigned ascii : {'a', 'Z', ' ', '\0'}) {
    EXPECT_FALSE(ShouldCommitNativeAscii(composing, after, ascii, false, true));
  }
}

TEST(NativeAsciiPolicyTest, RefusesKeysConsumedByServer) {
  auto state = EmptyState();
  state.consumed = true;
  EXPECT_FALSE(ShouldCommitNativeAscii(EmptyState(), state, '1',
                                       false, false));
}

TEST(NativeAsciiPolicyTest, IgnoresCommitStringFromPreviousKey) {
  auto before = EmptyState();
  before.commitString = "前一個字";
  const auto after = EmptyState();
  EXPECT_TRUE(ShouldCommitNativeAscii(before, after, '1', false,
                                      false));
}

TEST(NativeAsciiPolicyTest, RefusesKeysWithOtherModifiers) {
  const auto state = EmptyState();
  EXPECT_FALSE(ShouldCommitNativeAscii(state, state, '1', true,
                                       false));
}

TEST(NativeAsciiPolicyTest, RefusesWhenTipCompositionIsActive) {
  const auto state = EmptyState();
  EXPECT_FALSE(ShouldCommitNativeAscii(state, state, ';', false,
                                       true));
}
