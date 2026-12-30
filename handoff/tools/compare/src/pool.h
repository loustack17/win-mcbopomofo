#pragma once
#include "common.h"
inline void buildPool(Data& data, std::vector<std::vector<std::string>>& pool, std::set<std::string>& wanted) {
  Rng pr(11);
  for (int i = 0; i < 160; ++i) {
    std::vector<std::string> sentence;
    const size_t parts = 1 + pr.below(4);
    for (size_t p = 0; p < parts; ++p)
      for (auto& s : splitDash(pr.pick(data.phraseKeys)))
        if (s[0] != '_') sentence.push_back(s), wanted.insert(s);
    if (!sentence.empty()) pool.push_back(sentence);
  }
  // Short, repeated contexts make the override model and usage order matter.
  for (const char* k : {"ㄊㄚ-ㄉㄜ˙-ㄗㄞˋ", "ㄓㄨㄥ-ㄨㄣˊ-ㄕㄨ-ㄖㄨˋ", "ㄐㄧㄣ-ㄊㄧㄢ-ㄊㄧㄢ-ㄑㄧˋ", "ㄧˊ-ㄍㄜ˙-ㄖㄣˊ", "ㄗˋ-ㄏㄨㄟˋ"}) {
    pool.push_back(splitDash(k));
    for (auto& s : pool.back()) wanted.insert(s);
  }

  // Words whose value has another number of characters than readings.
  for (auto& k : data.phraseKeys) {
    if (k[0] == '_' || pool.size() > 420) continue;
    for (auto& v : data.values[k]) {
      size_t n = 0;
      for (unsigned char c : v) n += (c & 0xC0) != 0x80;
      if (n == splitDash(k).size()) continue;
      if (!pr.chance(12)) break;
      pool.push_back(splitDash(k));
      for (auto& s : pool.back()) wanted.insert(s);
      break;
    }
  }
}
