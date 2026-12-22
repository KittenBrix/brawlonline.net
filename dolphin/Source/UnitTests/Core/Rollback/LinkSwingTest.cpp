// Copyright 2026 Dolphin Emulator Project
// SPDX-License-Identifier: GPL-2.0-or-later

#include <gtest/gtest.h>

#include "BrawlOnline/Rollback/LinkSwing.h"

using Gprb::LinkSwing;
using Gprb::SwingInputDelay;

namespace
{
constexpr double PING_EVERY = 200;  // ms, before a game

// `seconds` of pongs from `at` on, `rtt` each; every `spike_every`-th one takes `spike` more.
double Pongs(LinkSwing& link, double at, double seconds, double rtt, int spike_every = 0,
             double spike = 0)
{
  const int n = static_cast<int>(seconds * 1000 / PING_EVERY);
  for (int i = 1; i <= n; ++i, at += PING_EVERY)
    link.Add(rtt + (spike_every && i % spike_every == 0 ? spike : 0), at);
  return at;
}
}  // namespace

TEST(LinkSwing, UnknownUntilEnoughPongs)
{
  LinkSwing link;
  EXPECT_FALSE(link.Get(0));
  for (int i = 0; i < 7; ++i)
    link.Add(60, i * PING_EVERY);
  EXPECT_FALSE(link.Get(7 * PING_EVERY));
  link.Add(60, 7 * PING_EVERY);
  ASSERT_TRUE(link.Get(8 * PING_EVERY));
  EXPECT_DOUBLE_EQ(link.Get(8 * PING_EVERY)->rtt_ms, 60);
  EXPECT_DOUBLE_EQ(link.Get(8 * PING_EVERY)->swing_ms, 0);
}

TEST(LinkSwing, ForgetsPongsOlderThanTheWindow)
{
  LinkSwing link;
  double at = Pongs(link, 0, 30, 300);
  at = Pongs(link, at, 31, 60);
  EXPECT_DOUBLE_EQ(link.Get(at)->rtt_ms, 60);
  EXPECT_DOUBLE_EQ(link.Get(at)->swing_ms, 0);
  // Nothing heard for the whole window: not known any more.
  EXPECT_FALSE(link.Get(at + LinkSwing::WINDOW_MS + 1));
}

// A calm last few seconds do not hide the spikes before them (the old one-second memory did).
TEST(LinkSwing, RemembersSpikesThroughACalmMoment)
{
  LinkSwing link;
  double at = Pongs(link, 0, 20, 60, 8, 250);
  at = Pongs(link, at, 5, 60);
  EXPECT_GT(link.Get(at)->swing_ms, 15);
  EXPECT_DOUBLE_EQ(link.Get(at)->rtt_ms, 60);
}

TEST(LinkSwing, SteadyLinkAddsNothingOnWifiAndOneFrameOnMobileData)
{
  LinkSwing link;
  const double at = Pongs(link, 0, 30, 60);
  EXPECT_EQ(SwingInputDelay(0, *link.Get(at), false), 1);
  EXPECT_EQ(SwingInputDelay(0, *link.Get(at), true), 2);
}

// A spike right before the game raises neither the round trip nor the swing to 7-9 frames.
TEST(LinkSwing, OneSpikeBeforeTheGameIsNotTheLink)
{
  LinkSwing link;
  double at = Pongs(link, 0, 29.2, 60);
  at = Pongs(link, at, 0.8, 360);
  EXPECT_EQ(SwingInputDelay(0, *link.Get(at), true), 2);
}

TEST(LinkSwing, AddsAtMostThreeFrames)
{
  LinkSwing link;
  const double at = Pongs(link, 0, 30, 60, 2, 1000);
  EXPECT_GT(link.Get(at)->swing_ms, 100);
  EXPECT_EQ(SwingInputDelay(0, {60, 500}, false), 4);
  EXPECT_EQ(SwingInputDelay(0, {60, 500}, true), 4);
}

// Every profile keeps its own pick as the base.
TEST(LinkSwing, ProfilesKeepTheirBase)
{
  for (const int level : {-1, 0, 1})
  {
    for (const double rtt : {20.0, 60.0, 100.0, 150.0, 250.0})
    {
      const int base = Gprb::Session::ProfileInputDelay(level, Gprb::Session::GameRoundTrip(rtt));
      EXPECT_EQ(SwingInputDelay(level, {rtt, 0}, false), base);
      EXPECT_EQ(SwingInputDelay(level, {rtt, 0}, true), base + 1);
      for (double swing = 0; swing < 400; swing += 7)
      {
        EXPECT_GE(SwingInputDelay(level, {rtt, swing}, true), base + 1);
        EXPECT_LE(SwingInputDelay(level, {rtt, swing}, true), base + 3);
      }
    }
  }
}

// In a match pings go out once a second: a rematch right after it still knows the link.
TEST(LinkSwing, InGamePongsCount)
{
  LinkSwing link;
  for (int i = 0; i < 25; ++i)
    link.Add(80, i * 1000.0);
  ASSERT_TRUE(link.Get(25000));
  EXPECT_DOUBLE_EQ(link.Get(25000)->rtt_ms, 80);
}
