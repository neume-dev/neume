cmake_minimum_required(VERSION 3.22)
project(NeumeMaxExternal LANGUAGES CXX)

set(NEUME_MAX_SDK "" CACHE PATH "Path to Max SDK Base v1.0.0")
set(MAX_HEADERS "${NEUME_MAX_SDK}/c74support/max-includes")
set(MSP_HEADERS "${NEUME_MAX_SDK}/c74support/msp-includes")
if(NOT EXISTS "${MAX_HEADERS}/ext.h" OR NOT EXISTS "${MSP_HEADERS}/z_dsp.h")
    message(FATAL_ERROR "Set NEUME_MAX_SDK to Cycling '74 Max SDK Base v1.0.0")
endif()

include(../shared/sdk.cmake)
add_library(neume_msp MODULE neume_msp.cpp)
target_compile_features(neume_msp PRIVATE cxx_std_17)
target_include_directories(neume_msp SYSTEM PRIVATE "${MAX_HEADERS}" "${MSP_HEADERS}")
target_link_libraries(neume_msp PRIVATE neume_sdk)
set_target_properties(neume_msp PROPERTIES PREFIX "" OUTPUT_NAME "neume.preview~")

if(APPLE)
    set_target_properties(neume_msp PROPERTIES BUNDLE TRUE BUNDLE_EXTENSION mxo
        MACOSX_BUNDLE_GUI_IDENTIFIER "dev.neume.max.preview")
    # Max resolves its own entry points when it loads an external.
    target_link_options(neume_msp PRIVATE "LINKER:-undefined,dynamic_lookup")
    add_custom_command(TARGET neume_msp POST_BUILD
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${NEUME_MAX_SDK}/script/PkgInfo"
            "$<TARGET_BUNDLE_DIR:neume_msp>/Contents/PkgInfo"
        VERBATIM)
elseif(WIN32)
    set_target_properties(neume_msp PROPERTIES SUFFIX ".mxe64")
    target_compile_definitions(neume_msp PRIVATE MAXAPI_USE_MSCRT WIN_VERSION)
    target_link_libraries(neume_msp PRIVATE
        "${MAX_HEADERS}/x64/MaxAPI.lib" "${MSP_HEADERS}/x64/MaxAudio.lib")
else()
    message(FATAL_ERROR "Build the Max external on macOS or Windows")
endif()
