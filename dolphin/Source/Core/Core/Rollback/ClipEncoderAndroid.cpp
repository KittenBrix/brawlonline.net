// Copyright 2026 Dolphin Emulator Project
// SPDX-License-Identifier: GPL-2.0-or-later

// ClipEncoder on Android (the phone app's Dolphin, Brawl Online test build): the phone's own encoders through the NDK's
// MediaCodec (H.264, hardware on every phone the app runs on) and AAC, written to MP4 with MediaMuxer. Linux uses
// FFmpeg (ClipEncoderFFmpeg.cpp), which the Android build doesn't link. So a phone renders highlights as the desktop
// does (ClipRecorder.h): frame-exact, with the game's sound, nothing else on the screen in the video.
//
// MediaCodec in synchronous mode: each frame and each block of samples is queued, and whatever the codec has encoded
// by then is taken out. The muxer starts once both tracks' formats are known (after their first encoded output); the
// samples that come before are kept until then.

#if defined(__ANDROID__)

#include "Core/Rollback/ClipEncoder.h"

#include <algorithm>
#include <cstring>
#include <deque>
#include <vector>

#include <fcntl.h>
#include <unistd.h>

#include <media/NdkMediaCodec.h>
#include <media/NdkMediaFormat.h>
#include <media/NdkMediaMuxer.h>

#include <fmt/format.h>

#include "Common/Logging/Log.h"

namespace Gprb::Clip
{
namespace
{
constexpr int AUDIO_BITRATE = 192'000;
constexpr int COLOR_FormatYUV420Planar = 19;
constexpr int COLOR_FormatYUV420SemiPlanar = 21;
constexpr int BUFFER_FLAG_CODEC_CONFIG = 2;
constexpr int BUFFER_FLAG_END_OF_STREAM = 4;
constexpr int64_t WAIT_US = 10'000;

struct Pending
{
  size_t track;  // 0 video, 1 audio
  std::vector<uint8_t> data;
  AMediaCodecBufferInfo info;
};

class AndroidEncoder final : public Encoder
{
public:
  ~AndroidEncoder() override
  {
    for (AMediaCodec* c : {m_video, m_audio})
    {
      if (c)
      {
        AMediaCodec_stop(c);
        AMediaCodec_delete(c);
      }
    }
    if (m_muxer)
      AMediaMuxer_delete(m_muxer);
    for (AMediaFormat* f : m_formats)
    {
      if (f)
        AMediaFormat_delete(f);
    }
    if (m_fd >= 0)
      close(m_fd);
  }

  bool Init(const std::string& path, int width, int height, int audio_rate, std::string* error)
  {
    m_width = width;
    m_height = height;
    m_audio_rate = audio_rate;
    m_fd = open(path.c_str(), O_CREAT | O_TRUNC | O_RDWR, 0644);
    if (m_fd < 0)
    {
      *error = "cannot write " + path;
      return false;
    }
    m_muxer = AMediaMuxer_new(m_fd, AMEDIAMUXER_OUTPUT_FORMAT_MPEG_4);
    if (!m_muxer)
    {
      *error = "the phone cannot write MP4";
      return false;
    }
    return OpenVideo(error) && OpenAudio(error);
  }

  bool WriteVideo(const u8* bgra, int stride, s64 pts, s64) override
  {
    if (!m_ok)
      return false;
    ToYuv(bgra, stride);
    if (!Queue(m_video, m_yuv.data(), m_yuv.size(), pts / 10, 0))
      return false;
    return Drain(false);
  }

  bool WriteAudio(const s16* samples, size_t frames, s64 pts) override
  {
    if (!m_ok)
      return false;
    const auto* bytes = reinterpret_cast<const uint8_t*>(samples);
    size_t left = frames * 4;  // stereo s16
    int64_t us = pts / 10;
    while (left > 0)
    {
      size_t done = 0;
      if (!Queue(m_audio, bytes, left, us, 0, &done))
        return false;
      bytes += done;
      left -= done;
      us += static_cast<int64_t>(done / 4) * 1'000'000 / m_audio_rate;
      if (!Drain(false))
        return false;
    }
    return true;
  }

  bool Finish() override
  {
    if (!m_ok)
      return false;
    Queue(m_video, nullptr, 0, m_last_video_us, BUFFER_FLAG_END_OF_STREAM);
    Queue(m_audio, nullptr, 0, m_last_audio_us, BUFFER_FLAG_END_OF_STREAM);
    if (!Drain(true))
      return false;
    if (!m_started)
      StartMuxer(true);  // No sound's format (no sound at all): the video alone.
    if (!m_started)
      return Fail("the encoder gave no video");
    if (!WritePending())
      return false;
    if (AMediaMuxer_stop(m_muxer) != AMEDIA_OK)
      return Fail("the MP4 could not be finished");
    AMediaMuxer_delete(m_muxer);
    m_muxer = nullptr;
    close(m_fd);
    m_fd = -1;
    return true;
  }

  std::string Error() const override { return m_error; }

private:
  bool OpenVideo(std::string* error)
  {
    m_video = AMediaCodec_createEncoderByType("video/avc");
    if (!m_video)
    {
      *error = "the phone has no H.264 encoder";
      return false;
    }
    // NV12 (semi-planar) is what phones' encoders take; I420 when one doesn't.
    for (int color : {COLOR_FormatYUV420SemiPlanar, COLOR_FormatYUV420Planar})
    {
      AMediaFormat* f = AMediaFormat_new();
      AMediaFormat_setString(f, AMEDIAFORMAT_KEY_MIME, "video/avc");
      AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_WIDTH, m_width);
      AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_HEIGHT, m_height);
      AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_COLOR_FORMAT, color);
      AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_BIT_RATE, VideoBitrate(m_height));
      AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_FRAME_RATE, 60);
      AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_I_FRAME_INTERVAL, 1);
      const media_status_t s = AMediaCodec_configure(m_video, f, nullptr, nullptr, AMEDIACODEC_CONFIGURE_FLAG_ENCODE);
      AMediaFormat_delete(f);
      if (s == AMEDIA_OK && AMediaCodec_start(m_video) == AMEDIA_OK)
      {
        m_nv12 = color == COLOR_FormatYUV420SemiPlanar;
        m_yuv.resize(static_cast<size_t>(m_width) * m_height * 3 / 2);
        INFO_LOG_FMT(BRAWLBACK, "clip: H.264 {}x{} ({})", m_width, m_height, m_nv12 ? "NV12" : "I420");
        return true;
      }
    }
    *error = fmt::format("the phone's H.264 encoder does not take {}x{}", m_width, m_height);
    return false;
  }

  bool OpenAudio(std::string* error)
  {
    m_audio = AMediaCodec_createEncoderByType("audio/mp4a-latm");
    if (!m_audio)
    {
      *error = "the phone has no AAC encoder";
      return false;
    }
    AMediaFormat* f = AMediaFormat_new();
    AMediaFormat_setString(f, AMEDIAFORMAT_KEY_MIME, "audio/mp4a-latm");
    AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_SAMPLE_RATE, m_audio_rate);
    AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_CHANNEL_COUNT, 2);
    AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_BIT_RATE, AUDIO_BITRATE);
    AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_AAC_PROFILE, 2);  // AAC LC
    AMediaFormat_setInt32(f, AMEDIAFORMAT_KEY_MAX_INPUT_SIZE, 16384);
    const media_status_t s = AMediaCodec_configure(m_audio, f, nullptr, nullptr, AMEDIACODEC_CONFIGURE_FLAG_ENCODE);
    AMediaFormat_delete(f);
    if (s != AMEDIA_OK || AMediaCodec_start(m_audio) != AMEDIA_OK)
    {
      *error = "the phone's AAC encoder did not start";
      return false;
    }
    return true;
  }

  // BGRA (top-down) to the encoder's YUV 4:2:0, BT.601 limited range.
  void ToYuv(const u8* bgra, int stride)
  {
    const int w = m_width, h = m_height;
    u8* y_plane = m_yuv.data();
    u8* u_plane = y_plane + w * h;
    u8* v_plane = u_plane + (w / 2) * (h / 2);
    for (int y = 0; y < h; ++y)
    {
      const u8* row = bgra + static_cast<size_t>(y) * stride;
      u8* out = y_plane + static_cast<size_t>(y) * w;
      for (int x = 0; x < w; ++x)
      {
        const int b = row[x * 4], g = row[x * 4 + 1], r = row[x * 4 + 2];
        out[x] = static_cast<u8>(((66 * r + 129 * g + 25 * b + 128) >> 8) + 16);
      }
    }
    for (int y = 0; y < h / 2; ++y)
    {
      const u8* r0 = bgra + static_cast<size_t>(y * 2) * stride;
      const u8* r1 = r0 + stride;
      for (int x = 0; x < w / 2; ++x)
      {
        const int i = x * 8;
        const int b = (r0[i] + r0[i + 4] + r1[i] + r1[i + 4]) / 4;
        const int g = (r0[i + 1] + r0[i + 5] + r1[i + 1] + r1[i + 5]) / 4;
        const int r = (r0[i + 2] + r0[i + 6] + r1[i + 2] + r1[i + 6]) / 4;
        const u8 u = static_cast<u8>(((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128);
        const u8 v = static_cast<u8>(((112 * r - 94 * g - 18 * b + 128) >> 8) + 128);
        if (m_nv12)
        {
          u8* uv = u_plane + static_cast<size_t>(y) * w + x * 2;
          uv[0] = u;
          uv[1] = v;
        }
        else
        {
          u_plane[static_cast<size_t>(y) * (w / 2) + x] = u;
          v_plane[static_cast<size_t>(y) * (w / 2) + x] = v;
        }
      }
    }
  }

  // Queues `size` bytes (at most what an input buffer holds: `done`), or the end of the stream.
  bool Queue(AMediaCodec* codec, const uint8_t* data, size_t size, int64_t us, uint32_t flags,
             size_t* done = nullptr)
  {
    for (int tries = 0; tries < 500; ++tries)
    {
      const ssize_t index = AMediaCodec_dequeueInputBuffer(codec, WAIT_US);
      if (index < 0)
      {
        // Full: take out what is encoded so the codec can go on.
        if (!Drain(false))
          return false;
        continue;
      }
      size_t capacity = 0;
      uint8_t* buffer = AMediaCodec_getInputBuffer(codec, index, &capacity);
      const size_t n = std::min(size, capacity);
      if (n > 0)
        std::memcpy(buffer, data, n);
      if (done)
        *done = n;
      if (codec == m_video)
        m_last_video_us = us;
      else
        m_last_audio_us = us;
      return AMediaCodec_queueInputBuffer(codec, index, 0, n, static_cast<uint64_t>(std::max<int64_t>(us, 0)),
                                          flags) == AMEDIA_OK ||
             Fail("the encoder refused a buffer");
    }
    return Fail("the encoder stopped taking input");
  }

  // Takes out what the codecs encoded; with `to_end` until both streams ended.
  bool Drain(bool to_end)
  {
    bool video_done = !to_end, audio_done = !to_end;
    for (int idle = 0; idle < (to_end ? 1000 : 1);)
    {
      bool any = false;
      if (!DrainOne(m_video, 0, to_end, &video_done, &any) || !DrainOne(m_audio, 1, to_end, &audio_done, &any))
        return false;
      if (to_end && video_done && audio_done)
        break;
      if (!any)
        ++idle;
      if (!to_end && !any)
        break;
    }
    return true;
  }

  bool DrainOne(AMediaCodec* codec, size_t track, bool to_end, bool* ended, bool* any)
  {
    for (;;)
    {
      if (*ended && to_end)
        return true;
      AMediaCodecBufferInfo info{};
      const ssize_t index = AMediaCodec_dequeueOutputBuffer(codec, &info, to_end ? WAIT_US : 0);
      if (index == AMEDIACODEC_INFO_TRY_AGAIN_LATER || index == AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED)
        return true;
      if (index == AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED)
      {
        if (m_formats[track])
          AMediaFormat_delete(m_formats[track]);
        m_formats[track] = AMediaCodec_getOutputFormat(codec);
        StartMuxer();
        *any = true;
        continue;
      }
      if (index < 0)
        return Fail("the encoder failed");
      *any = true;
      size_t size = 0;
      uint8_t* data = AMediaCodec_getOutputBuffer(codec, index, &size);
      if ((info.flags & BUFFER_FLAG_CODEC_CONFIG) == 0 && info.size > 0 && data)
      {
        Pending p{track, std::vector<uint8_t>(data + info.offset, data + info.offset + info.size), info};
        p.info.offset = 0;
        m_pending.push_back(std::move(p));
      }
      AMediaCodec_releaseOutputBuffer(codec, index, false);
      if (info.flags & BUFFER_FLAG_END_OF_STREAM)
        *ended = true;
      if (!WritePending())
        return false;
    }
  }

  // Starts the muxer once the video's format is known and the sound's too (`alone`: without it, at the end).
  void StartMuxer(bool alone = false)
  {
    if (m_started || !m_formats[0] || (!m_formats[1] && !alone))
      return;
    m_tracks[0] = AMediaMuxer_addTrack(m_muxer, m_formats[0]);
    if (m_formats[1])
      m_tracks[1] = AMediaMuxer_addTrack(m_muxer, m_formats[1]);
    if (m_tracks[0] < 0 || AMediaMuxer_start(m_muxer) != AMEDIA_OK)
    {
      Fail("the MP4 could not be started");
      return;
    }
    m_started = true;
  }

  bool WritePending()
  {
    if (!m_started)
      return true;
    while (!m_pending.empty())
    {
      Pending& p = m_pending.front();
      if (m_tracks[p.track] >= 0 &&
          AMediaMuxer_writeSampleData(m_muxer, m_tracks[p.track], p.data.data(), &p.info) != AMEDIA_OK)
      {
        return Fail("the MP4 could not be written");
      }
      m_pending.pop_front();
    }
    return true;
  }

  bool Fail(const std::string& error)
  {
    if (m_ok)
      ERROR_LOG_FMT(BRAWLBACK, "clip: {}", error);
    m_ok = false;
    m_error = error;
    return false;
  }

  int m_width = 0, m_height = 0, m_audio_rate = 48000;
  int m_fd = -1;
  AMediaMuxer* m_muxer = nullptr;
  AMediaCodec* m_video = nullptr;
  AMediaCodec* m_audio = nullptr;
  AMediaFormat* m_formats[2] = {nullptr, nullptr};
  ssize_t m_tracks[2] = {-1, -1};
  bool m_started = false;
  bool m_nv12 = true;
  bool m_ok = true;
  int64_t m_last_video_us = 0, m_last_audio_us = 0;
  std::vector<u8> m_yuv;
  std::deque<Pending> m_pending;
  std::string m_error;
};
}  // namespace

std::unique_ptr<Encoder> CreateEncoder(const std::string& path, int width, int height, int audio_rate,
                                       std::string* error)
{
  auto encoder = std::make_unique<AndroidEncoder>();
  if (!encoder->Init(path, width, height, audio_rate, error))
    return nullptr;
  return encoder;
}
}  // namespace Gprb::Clip

#endif
