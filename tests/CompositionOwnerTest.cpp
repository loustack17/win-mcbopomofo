#include <gtest/gtest.h>

#include <string>

#include "CompositionOwner.h"

using McBopomofo::CompositionOwner;
using McBopomofo::IPC::KeyEventPayload;
using McBopomofo::IPC::StateUpdatePayload;

namespace {

constexpr uint64_t kFirst = 1;
constexpr uint64_t kSecond = 2;

// Composes the characters it is given; a reset commits them.
class CompositionOwnerTest : public testing::Test {
 protected:
  CompositionOwner::Reply Press(uint64_t clientId, char character) {
    KeyEventPayload key{};
    key.ascii = character;
    key.clientId = clientId;
    return owner_.press(key);
  }

  CompositionOwner::Reply Select(uint64_t clientId) {
    return owner_.select({0, clientId});
  }

  CompositionOwner::Reply Reset(uint64_t clientId) {
    return owner_.reset({clientId});
  }

  StateUpdatePayload shown_;
  int selections_ = 0;
  CompositionOwner owner_{shown_,
                          {[this](const KeyEventPayload& key) {
                             shown_.composingBuffer +=
                                 static_cast<char>(key.ascii);
                             shown_.tooltip = "tooltip";
                             shown_.candidates = {"candidate"};
                             return true;
                           },
                           [this](int) { ++selections_; },
                           [this] {
                             shown_.commitString += shown_.composingBuffer;
                             shown_.composingBuffer.clear();
                             shown_.tooltip.clear();
                             shown_.candidates.clear();
                           }}};
};

TEST_F(CompositionOwnerTest, TheComposingClientKeepsItsComposition) {
  Press(kFirst, 'a');
  const auto reply = Press(kFirst, 'b');
  EXPECT_TRUE(reply.state.consumed);
  EXPECT_EQ(reply.state.composingBuffer, "ab");
  EXPECT_EQ(reply.state.commitString, "");
}

TEST_F(CompositionOwnerTest, TheComposingClientSelects) {
  Press(kFirst, 'a');
  EXPECT_EQ(Select(kFirst).state.composingBuffer, "a");
  EXPECT_EQ(selections_, 1);
}

TEST_F(CompositionOwnerTest, AnotherClientDoesNotSelect) {
  Press(kFirst, 'a');
  const auto reply = Select(kSecond);
  EXPECT_EQ(selections_, 0);
  EXPECT_FALSE(reply.updatesPopup);
  EXPECT_EQ(reply.state.composingBuffer, "");
  EXPECT_TRUE(reply.state.candidates.empty());
}

TEST_F(CompositionOwnerTest, TheComposingClientResets) {
  Press(kFirst, 'a');
  const auto reply = Reset(kFirst);
  EXPECT_TRUE(reply.updatesPopup);
  EXPECT_EQ(reply.state.commitString, "a");
  EXPECT_EQ(reply.state.composingBuffer, "");
}

TEST_F(CompositionOwnerTest, AnotherClientStartsFromAnEmptyState) {
  Press(kFirst, 'a');
  const auto reply = Press(kSecond, 'b');
  EXPECT_EQ(reply.state.composingBuffer, "b");
  EXPECT_EQ(reply.state.commitString, "");
}

TEST_F(CompositionOwnerTest, FinishedTextGoesToItsClientOnce) {
  Press(kFirst, 'a');
  Press(kSecond, 'b');

  const auto reply = Reset(kFirst);
  EXPECT_EQ(reply.state.commitString, "a");
  EXPECT_EQ(Reset(kFirst).state.commitString, "");
  EXPECT_EQ(shown_.composingBuffer, "b");
}

TEST_F(CompositionOwnerTest, AnotherClientsResetRevealsAndChangesNothing) {
  Press(kFirst, 'a');
  const auto reply = Reset(kSecond);
  EXPECT_FALSE(reply.updatesPopup);
  EXPECT_TRUE(reply.state.consumed);
  EXPECT_EQ(reply.state.commitString, "");
  EXPECT_EQ(reply.state.composingBuffer, "");
  EXPECT_EQ(reply.state.tooltip, "");
  EXPECT_TRUE(reply.state.candidates.empty());
  EXPECT_EQ(shown_.composingBuffer, "a");
}

TEST_F(CompositionOwnerTest, FinishedTextComesBeforeTheNextReply) {
  Press(kFirst, 'a');
  Press(kSecond, 'b');

  const auto reply = Press(kFirst, 'c');
  EXPECT_EQ(reply.state.commitString, "a");
  EXPECT_EQ(reply.state.composingBuffer, "c");
  EXPECT_EQ(Reset(kSecond).state.commitString, "b");
}

TEST_F(CompositionOwnerTest, OnlyTheLatestTextsAreKept) {
  constexpr uint64_t kClients = 18;
  for (uint64_t client = 1; client <= kClients; ++client) {
    Press(client, 'a');
  }
  // All but the last were finished; the oldest one has been dropped.
  EXPECT_EQ(Reset(1).state.commitString, "");
  EXPECT_EQ(Reset(2).state.commitString, "a");
  EXPECT_EQ(Reset(kClients - 1).state.commitString, "a");
}

}  // namespace
