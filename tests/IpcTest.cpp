#include <gtest/gtest.h>

#include "Ipc.h"

using namespace McBopomofo;

TEST(IpcTest, StateUpdateRoundTripsMultilineStrings) {
  IPC::StateUpdatePayload payload;
  payload.consumed = true;
  payload.commitString = "line1\nline2";
  payload.composingBuffer = "compose\nbuffer";
  payload.cursorIndex = 3;
  payload.candidateIndex = 2;
  payload.markStart = 1;
  payload.markEnd = 4;
  payload.tooltip = "tip\ntext";
  payload.candidateKeys = "asdfghjkl";
  payload.candidateKeysCount = 8;
  payload.candidates = {"一二三", "一〢三〤\n千單位", "plain"};

  std::string serialized = IPC::SerializeStateUpdate(payload);

  IPC::StateUpdatePayload decoded;
  ASSERT_TRUE(IPC::DeserializeStateUpdate(serialized, decoded));
  EXPECT_EQ(decoded.consumed, payload.consumed);
  EXPECT_EQ(decoded.commitString, payload.commitString);
  EXPECT_EQ(decoded.composingBuffer, payload.composingBuffer);
  EXPECT_EQ(decoded.cursorIndex, payload.cursorIndex);
  EXPECT_EQ(decoded.candidateIndex, payload.candidateIndex);
  EXPECT_EQ(decoded.markStart, payload.markStart);
  EXPECT_EQ(decoded.markEnd, payload.markEnd);
  EXPECT_EQ(decoded.tooltip, payload.tooltip);
  EXPECT_EQ(decoded.candidateKeys, payload.candidateKeys);
  EXPECT_EQ(decoded.candidateKeysCount, payload.candidateKeysCount);
  EXPECT_EQ(decoded.candidates, payload.candidates);
}

TEST(IpcTest, RejectsTruncatedSizedStringPayload) {
  std::string malformed =
      "1\n"
      "0\n"
      "0\n"
      "0\n"
      "0\n"
      "-1\n"
      "-1\n"
      "0\n"
      "0\n"
      "0\n"
      "0\n"
      "1\n"
      "5\n"
      "abc";

  IPC::StateUpdatePayload decoded;
  EXPECT_FALSE(IPC::DeserializeStateUpdate(malformed, decoded));
}

TEST(IpcTest, ClientSettingsRoundTrip) {
  IPC::ClientSettingsPayload payload;
  payload.shiftToggleOpenClose = false;

  std::string serialized = IPC::SerializeClientSettings(payload);

  IPC::ClientSettingsPayload decoded;
  ASSERT_TRUE(IPC::DeserializeClientSettings(serialized, decoded));
  EXPECT_EQ(decoded.shiftToggleOpenClose, payload.shiftToggleOpenClose);
  EXPECT_TRUE(IPC::IsGetSettingsCommand(IPC::SerializeGetSettings()));
}

TEST(IpcTest, ToggleSettingRoundTrip) {
  for (auto setting : {IPC::ToggledSetting::kAssociatedPhrases,
                       IPC::ToggledSetting::kHalfWidthPunctuation,
                       IPC::ToggledSetting::kChineseConversion,
                       IPC::ToggledSetting::kFontAnnotation}) {
    IPC::ToggleSettingPayload decoded{};
    ASSERT_TRUE(IPC::DeserializeToggleSetting(
        IPC::SerializeToggleSetting({setting}), decoded));
    EXPECT_EQ(decoded.setting, setting);
  }
  EXPECT_EQ(
      IPC::SerializeToggleSetting({IPC::ToggledSetting::kHalfWidthPunctuation}),
      "9\n1\n");
}

TEST(IpcTest, RejectsMalformedToggleSetting) {
  IPC::ToggleSettingPayload decoded{};
  for (const char* malformed : {"", "9\n", "8\n1\n", "9\n4\n", "9\n-1\n",
                                "9\n1x\n", "9\n\n", "9\n1\n0\n"}) {
    EXPECT_FALSE(IPC::DeserializeToggleSetting(malformed, decoded))
        << malformed;
  }
}

TEST(IpcTest, LanguageBarSettingsRoundTrip) {
  EXPECT_EQ(IPC::SerializeGetLanguageBarSettings(), "8\n");
  EXPECT_TRUE(IPC::IsGetLanguageBarSettingsCommand(
      IPC::SerializeGetLanguageBarSettings()));
  EXPECT_FALSE(
      IPC::IsGetLanguageBarSettingsCommand(IPC::SerializeGetSettings()));

  IPC::LanguageBarSettingsPayload payload;
  payload.halfWidthPunctuation = true;
  payload.fontAnnotation = true;
  const std::string serialized = IPC::SerializeLanguageBarSettings(payload);
  EXPECT_EQ(serialized, "0\n1\n0\n1\n");

  IPC::LanguageBarSettingsPayload decoded;
  ASSERT_TRUE(IPC::DeserializeLanguageBarSettings(serialized, decoded));
  EXPECT_EQ(decoded.associatedPhrases, payload.associatedPhrases);
  EXPECT_EQ(decoded.halfWidthPunctuation, payload.halfWidthPunctuation);
  EXPECT_EQ(decoded.chineseConversion, payload.chineseConversion);
  EXPECT_EQ(decoded.fontAnnotation, payload.fontAnnotation);
}

TEST(IpcTest, RejectsMalformedLanguageBarSettings) {
  for (const char* malformed :
       {"", "1\n1\n1\n", "1\n1\n1\n2\n", "1\n1\n1\nyes\n", "1\n1\n1\n1\n1\n"}) {
    IPC::LanguageBarSettingsPayload decoded;
    EXPECT_FALSE(IPC::DeserializeLanguageBarSettings(malformed, decoded))
        << malformed;
    EXPECT_FALSE(decoded.associatedPhrases) << malformed;
  }
}

TEST(IpcTest, ProcessDisabledQueryRoundTrip) {
  IPC::ProcessDisabledQueryPayload query;
  query.processName = "SheepShaver.exe";

  std::string serializedQuery = IPC::SerializeProcessDisabledQuery(query);

  IPC::ProcessDisabledQueryPayload decodedQuery;
  ASSERT_TRUE(
      IPC::DeserializeProcessDisabledQuery(serializedQuery, decodedQuery));
  EXPECT_EQ(decodedQuery.processName, query.processName);

  IPC::ProcessDisabledResponsePayload response;
  response.disabled = true;

  std::string serializedResponse =
      IPC::SerializeProcessDisabledResponse(response);

  IPC::ProcessDisabledResponsePayload decodedResponse;
  ASSERT_TRUE(IPC::DeserializeProcessDisabledResponse(serializedResponse,
                                                      decodedResponse));
  EXPECT_EQ(decodedResponse.disabled, response.disabled);
}

TEST(IpcTest, KeyEventRoundTripsLayoutAnchor) {
  IPC::KeyEventPayload payload;
  payload.vk = 'A';
  payload.ascii = 'a';
  payload.shift = false;
  payload.ctrl = true;
  payload.hasCoords = true;
  payload.ownerHwnd = 1234;
  payload.anchorLeft = 10;
  payload.anchorTop = 20;
  payload.anchorRight = 30;
  payload.anchorBottom = 40;

  std::string serialized = IPC::SerializeKeyEvent(payload);

  IPC::KeyEventPayload decoded;
  ASSERT_TRUE(IPC::DeserializeKeyEvent(serialized, decoded));
  EXPECT_EQ(decoded.vk, payload.vk);
  EXPECT_EQ(decoded.ascii, payload.ascii);
  EXPECT_EQ(decoded.shift, payload.shift);
  EXPECT_EQ(decoded.ctrl, payload.ctrl);
  EXPECT_EQ(decoded.hasCoords, payload.hasCoords);
  EXPECT_EQ(decoded.ownerHwnd, payload.ownerHwnd);
  EXPECT_EQ(decoded.anchorLeft, payload.anchorLeft);
  EXPECT_EQ(decoded.anchorTop, payload.anchorTop);
  EXPECT_EQ(decoded.anchorRight, payload.anchorRight);
  EXPECT_EQ(decoded.anchorBottom, payload.anchorBottom);
}

TEST(IpcTest, KeyEventRejectsLegacyPayloadWithoutLayoutAnchor) {
  std::string legacy =
      "1\n"
      "65\n"
      "97\n"
      "0\n"
      "1\n";

  IPC::KeyEventPayload decoded;
  EXPECT_FALSE(IPC::DeserializeKeyEvent(legacy, decoded));
}

TEST(IpcTest, KeyEventRejectsLegacyExplicitNoLayoutAnchor) {
  std::string noLayout =
      "1\n"
      "65\n"
      "97\n"
      "0\n"
      "1\n"
      "0\n";

  IPC::KeyEventPayload decoded;
  EXPECT_FALSE(IPC::DeserializeKeyEvent(noLayout, decoded));
}

TEST(IpcTest, KeyEventRejectsPayloadWithRemovedDpiScale) {
  std::string removedDpiScalePayload =
      "1\n"     // CMD_KEY_EVENT
      "65\n"    // vk
      "97\n"    // ascii
      "0\n"     // shift
      "1\n"     // ctrl
      "1\n"     // removed dpiScale field
      "1\n"     // hasCoords
      "5678\n"  // ownerHwnd
      "100\n"   // anchorLeft
      "200\n"   // anchorTop
      "300\n"   // anchorRight
      "400\n";  // anchorBottom

  IPC::KeyEventPayload decoded;
  EXPECT_FALSE(IPC::DeserializeKeyEvent(removedDpiScalePayload, decoded));
}

TEST(IpcTest, ClientIdsRoundTrip) {
  constexpr uint64_t kClientId = 0x123456789ABCDEF0;

  IPC::KeyEventPayload key{};
  key.clientId = kClientId;
  IPC::KeyEventPayload decodedKey{};
  ASSERT_TRUE(
      IPC::DeserializeKeyEvent(IPC::SerializeKeyEvent(key), decodedKey));
  EXPECT_EQ(decodedKey.clientId, kClientId);

  IPC::SelectCandidatePayload selection{3, kClientId};
  IPC::SelectCandidatePayload decodedSelection{};
  ASSERT_TRUE(IPC::DeserializeSelectCandidate(
      IPC::SerializeSelectCandidate(selection), decodedSelection));
  EXPECT_EQ(decodedSelection.index, 3);
  EXPECT_EQ(decodedSelection.clientId, kClientId);

  IPC::ResetPayload reset;
  ASSERT_TRUE(IPC::DeserializeReset(IPC::SerializeReset({kClientId}), reset));
  EXPECT_EQ(reset.clientId, kClientId);
}

TEST(IpcTest, MessagesWithoutAClientIdMeanClientZero) {
  IPC::KeyEventPayload key{};
  key.clientId = 9;
  ASSERT_TRUE(
      IPC::DeserializeKeyEvent("1\n65\n97\n0\n0\n0\n0\n0\n0\n0\n0\n", key));
  EXPECT_EQ(key.clientId, 0u);

  IPC::SelectCandidatePayload selection{0, 9};
  ASSERT_TRUE(IPC::DeserializeSelectCandidate("2\n4\n", selection));
  EXPECT_EQ(selection.index, 4);
  EXPECT_EQ(selection.clientId, 0u);

  IPC::ResetPayload reset{9};
  ASSERT_TRUE(IPC::DeserializeReset("0\n", reset));
  EXPECT_EQ(reset.clientId, 0u);
}
