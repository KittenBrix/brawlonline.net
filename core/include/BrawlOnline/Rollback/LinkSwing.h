// Copyright 2026 Dolphin Emulator Project
// SPDX-License-Identifier: GPL-2.0-or-later

// Android: how much a link's round trip swings, over its last 30 seconds, and the input delay a
// profile picks for it (GameplaySession.cpp, SwingDelay). A mobile network's round trip jumps by
// 50-300 ms for a moment every few seconds. Until 2026-12-22 the delay followed smoothed values
// that remembered about a second of pings: a calm second before a game hid the jumps, and a
// jump in it gave up to 9 frames, either one for the whole game.

#pragma once

#include <algorithm>
#include <cmath>
#include <deque>
#include <optional>
#include <vector>

#include "BrawlOnline/Rollback/GameplaySession.h"

namespace Gprb
{
class LinkSwing
{
public:
  static constexpr double WINDOW_MS = 30000;
  // The pongs it takes to know a link (1.6 s of them before a game).
  static constexpr size_t MIN_PONGS = 8;

  struct Link
  {
    double rtt_ms;    // the median round trip: a jump does not move it
    double swing_ms;  // the mean distance from it
  };

  // A pong's round trip, at `at_ms` (any steady clock).
  void Add(double rtt_ms, double at_ms)
  {
    m_pongs.push_back({at_ms, rtt_ms});
    while (m_pongs.front().at_ms < at_ms - WINDOW_MS)
      m_pongs.pop_front();
  }

  // The link over the WINDOW_MS before `now_ms`; nullopt with under MIN_PONGS in it.
  std::optional<Link> Get(double now_ms) const
  {
    std::vector<double> rtts;
    for (const Pong& p : m_pongs)
    {
      if (p.at_ms >= now_ms - WINDOW_MS)
        rtts.push_back(p.rtt_ms);
    }
    if (rtts.size() < MIN_PONGS)
      return std::nullopt;
    const auto middle = rtts.begin() + rtts.size() / 2;
    std::nth_element(rtts.begin(), middle, rtts.end());
    const double median = *middle;
    double sum = 0;
    for (const double rtt : rtts)
      sum += std::abs(rtt - median);
    return Link{median, sum / rtts.size()};
  }

private:
  struct Pong
  {
    double at_ms, rtt_ms;
  };
  std::deque<Pong> m_pongs;
};

// The most frames a link's swings add to a profile's delay.
constexpr int MAX_SWING_FRAMES = 3;

// A profile's delay on a link: its pick at the median round trip, plus what twice the swing adds
// to that (as TCP times out on RTT + 4 RTTVAR), at most MAX_SWING_FRAMES. On mobile data always
// at least a frame: a calm half minute there does not promise a calm game.
inline int SwingInputDelay(int level, const LinkSwing::Link& link, bool mobile_data)
{
  using namespace Session;
  const int base = ProfileInputDelay(level, GameRoundTrip(link.rtt_ms));
  const int swung = ProfileInputDelay(level, GameRoundTrip(link.rtt_ms + 2 * link.swing_ms));
  return base + std::clamp(swung - base, mobile_data ? 1 : 0, MAX_SWING_FRAMES);
}
}  // namespace Gprb
