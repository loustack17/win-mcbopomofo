#include "QueryInterval.h"

#include <gtest/gtest.h>

using McBopomofo::TSF::QueryInterval;

TEST(QueryIntervalTest, IsOverBeforeTheFirstQuery) {
  const QueryInterval interval;
  EXPECT_TRUE(interval.isOver(0));
  EXPECT_TRUE(interval.isOver(5000));
}

TEST(QueryIntervalTest, IsOverASecondAfterTheLastQuery) {
  QueryInterval interval;
  for (const uint64_t start : {0, 400, 5000}) {
    interval.restart(start);
    EXPECT_FALSE(interval.isOver(start)) << start;
    EXPECT_FALSE(interval.isOver(start + 999)) << start;
    EXPECT_TRUE(interval.isOver(start + 1000)) << start;
  }
}
