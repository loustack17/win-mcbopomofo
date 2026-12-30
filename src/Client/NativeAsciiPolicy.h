#pragma once

#include "Ipc.h"

namespace McBopomofo::TSF {

inline bool ShouldCommitNativeAscii(
    const IPC::StateUpdatePayload& before,
    const IPC::StateUpdatePayload& after, unsigned ascii,
    bool otherModifier, bool hasComposition) {
  const bool nothingShown =
      after.composingBuffer.empty() && after.candidates.empty();
  // Kept text delivered with the reply ends what was shown before.
  const bool nothingToEnd = !after.commitString.empty() ||
                            (before.composingBuffer.empty() &&
                             before.candidates.empty() && !hasComposition);
  const bool digit = ascii >= '0' && ascii <= '9';
  const bool upperLetter = ascii >= 'A' && ascii <= 'Z';
  const bool lowerLetter = ascii >= 'a' && ascii <= 'z';
  const bool punctuation = ascii >= 0x21 && ascii <= 0x7e && !digit &&
                           !upperLetter && !lowerLetter;

  return (digit || punctuation) && nothingShown && nothingToEnd &&
         !after.consumed && !otherModifier;
}

}
