cmake_minimum_required(VERSION 3.22)
project(NeumeRackPreview LANGUAGES CXX)

set(NEUME_RACK_SDK "" CACHE PATH "Path to the Rack 2.6.6 SDK")
if(NOT EXISTS "${NEUME_RACK_SDK}/include/rack.hpp")
    message(FATAL_ERROR "Set NEUME_RACK_SDK to the Rack 2.6.6 SDK directory")
endif()
find_library(RACK_LIBRARY NAMES Rack PATHS "${NEUME_RACK_SDK}" NO_DEFAULT_PATH REQUIRED)

include(../shared/sdk.cmake)
add_library(NeumeRack MODULE ScoreCv.cpp)
target_compile_features(NeumeRack PRIVATE cxx_std_17)
target_include_directories(NeumeRack SYSTEM PRIVATE "${NEUME_RACK_SDK}/include" "${NEUME_RACK_SDK}/dep/include")
target_link_libraries(NeumeRack PRIVATE "${RACK_LIBRARY}" neume_sdk)
set_target_properties(NeumeRack PROPERTIES
    PREFIX "" OUTPUT_NAME "plugin" LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/Neume")
if(APPLE)
    set_target_properties(NeumeRack PROPERTIES SUFFIX ".dylib" BUILD_WITH_INSTALL_RPATH TRUE
        INSTALL_RPATH "@loader_path/../../..")
    target_link_options(NeumeRack PRIVATE "LINKER:-undefined,dynamic_lookup")
endif()
add_custom_command(TARGET NeumeRack POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${CMAKE_CURRENT_SOURCE_DIR}/plugin.json" "$<TARGET_FILE_DIR:NeumeRack>"
    COMMAND "${CMAKE_COMMAND}" -E copy_directory "${CMAKE_CURRENT_SOURCE_DIR}/../shared/fixtures" "$<TARGET_FILE_DIR:NeumeRack>/fixtures"
    VERBATIM)

enable_testing()
add_executable(neume_rack_preview_probe probe.cpp)
target_compile_features(neume_rack_preview_probe PRIVATE cxx_std_17)
target_link_libraries(neume_rack_preview_probe PRIVATE neume_sdk)
add_test(NAME neume_rack_preview_probe
    COMMAND neume_rack_preview_probe "${CMAKE_CURRENT_SOURCE_DIR}/../shared/fixtures")
