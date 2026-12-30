#pragma once

#include "Ipc.h"

namespace McBopomofo::TSF {

inline bool ShouldCommitNativeAscii(
    const IPC::StateUpdatePayload& before,
    const IPC::StateUpdatePayload& after, unsigned ascii,
    bool otherModifier, bool hasComposition) {
  const bool emptyState = before.composingBuffer.empty() &&
                          before.candidates.empty() &&
                          after.composingBuffer.empty() &&
                          after.candidates.empty() &&
                          after.commitString.empty();
  const bool digit = ascii >= '0' && ascii <= '9';
  const bool upperLetter = ascii >= 'A' && ascii <= 'Z';
  const bool lowerLetter = ascii >= 'a' && ascii <= 'z';
  const bool punctuation = ascii >= 0x21 && ascii <= 0x7e && !digit &&
                           !upperLetter && !lowerLetter;

  return (digit || punctuation) && emptyState &&
         !after.consumed && !otherModifier && !hasComposition;
}

}
