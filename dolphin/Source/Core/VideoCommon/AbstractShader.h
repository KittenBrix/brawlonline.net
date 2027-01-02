// Copyright 2017 Dolphin Emulator Project
// SPDX-License-Identifier: GPL-2.0-or-later

#pragma once

#include <cstddef>
#include <string>
#include <vector>

#include "Common/CommonTypes.h"

// Note: not directly used in this file
// but done here to avoid specifying in
// every derived class that needs it
namespace VideoCommon
{
class ShaderIncluder;
}

enum class ShaderStage
{
  Vertex,
  Geometry,
  Pixel,
  Compute
};

class AbstractShader
{
public:
  explicit AbstractShader(ShaderStage stage) : m_stage(stage) {}
  virtual ~AbstractShader() = default;

  ShaderStage GetStage() const { return m_stage; }

  // Shader binaries represent the input source code in a lower-level form. e.g. SPIR-V or DXBC.
  // The shader source code is not required to create a shader object from the binary.
  using BinaryData = std::vector<u8>;
  virtual BinaryData GetBinary() const { return {}; }

protected:
  ShaderStage m_stage;
};

// Brawl Online (Android): shaders this thread makes while one of these is there may be compiled later, when something
// needs them. For the saved pipelines: OpenGL ES has those finished but not their shaders, and compiling the shaders
// again just to look the pipeline up took over 20 s of every start (Android says "isn't responding" then).
class DeferShaderCompiles
{
public:
  DeferShaderCompiles() { s_on = true; }
  ~DeferShaderCompiles() { s_on = false; }
  DeferShaderCompiles(const DeferShaderCompiles&) = delete;
  DeferShaderCompiles& operator=(const DeferShaderCompiles&) = delete;
  static bool IsOn() { return s_on; }

private:
  static inline thread_local bool s_on = false;
};
