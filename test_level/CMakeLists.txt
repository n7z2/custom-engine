# The Apartment's classes (src/*.cpp) as the library its editor and game load,
# Binaries/Apartment.dll. Open this folder in Visual Studio, or from the engine's:
#
#     cmake -S test_level -B test_level/build
#     cmake --build test_level/build --config RelWithDebInfo
#
# `cargo build` builds it too (build.rs), for the Apartment's editor, game and tests.
cmake_minimum_required(VERSION 3.20)
project(Apartment CXX)
set(NOS_ENGINE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/.." CACHE PATH "The engine's folder")
include("${NOS_ENGINE_DIR}/crates/nos_engine/cmake/NosGame.cmake")
nos_add_game(Apartment src)
