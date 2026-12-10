# Builds "Patchwork Lab.vst3" from the CLAP with clap-wrapper (MIT), against
# the VST3 SDK (MIT since 3.8). No GPL code is involved.
#
#   cmake -S packaging/vst3 -B target/vst3 -DCMAKE_BUILD_TYPE=Release
#   cmake --build target/vst3
#
# On Linux and Windows the VST3 loads "Patchwork Lab.clap" from the standard
# CLAP folders (~/.clap, /usr/lib/clap, %COMMONPROGRAMFILES%\CLAP ...), so
# both files are installed. On macOS it is embedded with
# -DPL_CLAP=/path/to/Patchwork Lab.clap.
cmake_minimum_required(VERSION 3.21)
set(CMAKE_CXX_STANDARD 17)
# everything is linked into a plug-in (shared module)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(CMAKE_OSX_ARCHITECTURES "arm64;x86_64" CACHE STRING "")
set(CMAKE_OSX_DEPLOYMENT_TARGET "11.0" CACHE STRING "")

# clap-wrapper's own libraries use the static MSVC runtime (/MT); match it, so
# the plug-in also needs no Visual C++ redistributable.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>" CACHE STRING "")

project(patchwork-lab-vst3 VERSION 0.1.0 LANGUAGES C CXX)
if (APPLE)
    # clap-wrapper's macOS sources are Objective-C++
    enable_language(OBJC OBJCXX)
endif()

include(FetchContent)
set(CLAP_WRAPPER_DOWNLOAD_DEPENDENCIES TRUE CACHE BOOL "" FORCE)
FetchContent_Declare(clap-wrapper
    GIT_REPOSITORY https://github.com/free-audio/clap-wrapper.git
    # pinned, same as Session Drummer: newer wrappers may derive VST3 ids differently
    GIT_TAG c3a2531a5e66572b4246fc64271e2103d0de37bb)
FetchContent_MakeAvailable(clap-wrapper)

add_library(patchwork_lab_vst3 MODULE)
if (APPLE AND DEFINED PL_CLAP)
    target_add_vst3_wrapper(TARGET patchwork_lab_vst3 OUTPUT_NAME "Patchwork Lab" MACOS_EMBEDDED_CLAP_LOCATION "${PL_CLAP}")
else()
    target_add_vst3_wrapper(TARGET patchwork_lab_vst3 OUTPUT_NAME "Patchwork Lab")
endif()
