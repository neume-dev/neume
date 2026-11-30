cmake_minimum_required(VERSION 3.22)
project(NeumeJucePreview VERSION 0.1.0 LANGUAGES C CXX)

set(NEUME_JUCE "" CACHE PATH "Path to the JUCE 9.0.6 source")
if(NOT EXISTS "${NEUME_JUCE}/CMakeLists.txt")
    message(FATAL_ERROR "Set NEUME_JUCE to the JUCE 9.0.6 checkout")
endif()

include(../shared/sdk.cmake)
add_subdirectory("${NEUME_JUCE}" "${CMAKE_CURRENT_BINARY_DIR}/JUCE" EXCLUDE_FROM_ALL)
get_directory_property(JUCE_SDK_VERSION DIRECTORY "${NEUME_JUCE}" DEFINITION JUCE_VERSION)
if(NOT JUCE_SDK_VERSION VERSION_EQUAL "9.0.6")
    message(FATAL_ERROR "The reference processor requires JUCE 9.0.6")
endif()

set(FIXTURES)
foreach(RATE 44100 48000)
    foreach(EXT tracks neub)
        list(APPEND FIXTURES
            "${CMAKE_CURRENT_SOURCE_DIR}/../shared/fixtures/cycle-flower-${RATE}.${EXT}"
            "${CMAKE_CURRENT_SOURCE_DIR}/../shared/fixtures/yaman-in-teental-${RATE}-tuned.${EXT}")
    endforeach()
endforeach()
juce_add_binary_data(NeumePreviewFixtures SOURCES ${FIXTURES})

juce_add_plugin(NeumePreview
    COMPANY_NAME Neume
    BUNDLE_ID dev.neume.juce.preview
    PLUGIN_MANUFACTURER_CODE Neum
    PLUGIN_CODE NvPr
    PRODUCT_NAME "Neume Preview"
    FORMATS Standalone VST3
    IS_SYNTH TRUE
    NEEDS_MIDI_INPUT FALSE
    NEEDS_MIDI_OUTPUT FALSE
    COPY_PLUGIN_AFTER_BUILD FALSE)
target_sources(NeumePreview PRIVATE Processor.cpp Processor.hpp)
target_compile_features(NeumePreview PUBLIC cxx_std_17)
target_compile_definitions(NeumePreview PUBLIC
    JUCE_WEB_BROWSER=0 JUCE_USE_CURL=0 JUCE_VST3_CAN_REPLACE_VST2=0)
target_link_libraries(NeumePreview PRIVATE juce::juce_audio_utils
    neume_sdk NeumePreviewFixtures juce::juce_recommended_config_flags)

enable_testing()
add_executable(neume_juce_probe probe.cpp)
target_link_libraries(neume_juce_probe PRIVATE NeumePreview juce::juce_audio_processors neume_sdk)
add_test(NAME neume_juce_probe COMMAND neume_juce_probe)
