# 独立开发构建，客户端和服务端的默认构建都不查找 SDK。
cmake_minimum_required(VERSION 3.22)
project(mw_debris LANGUAGES CXX)

find_package(PhysX 5.9.1 EXACT CONFIG REQUIRED)
add_library(mw_debris SHARED debris.cpp)
target_compile_features(mw_debris PUBLIC cxx_std_17)
target_compile_definitions(mw_debris PRIVATE MW_DEBRIS_BUILD)
target_link_libraries(mw_debris PRIVATE PhysX::PhysX PhysX::PhysXCommon
    PhysX::PhysXFoundation PhysX::PhysXExtensions)
set_target_properties(mw_debris PROPERTIES CXX_VISIBILITY_PRESET hidden
    VISIBILITY_INLINES_HIDDEN YES)

add_executable(debris_smoke smoke.cpp)
target_link_libraries(debris_smoke PRIVATE mw_debris)
if(MSVC)
    target_compile_options(mw_debris PRIVATE /utf-8)
    target_compile_options(debris_smoke PRIVATE /utf-8)
endif()
