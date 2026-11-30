# Link a locally built Neume SDK archive without downloading build inputs.
set(NEUME_SDK_LIBRARY "" CACHE FILEPATH "Path to the Neume static SDK library")
if(NOT EXISTS "${NEUME_SDK_LIBRARY}")
    message(FATAL_ERROR "Set NEUME_SDK_LIBRARY to the result of cargo build -p neume-sdk")
endif()

add_library(neume_sdk STATIC IMPORTED GLOBAL)
set_target_properties(neume_sdk PROPERTIES
    IMPORTED_LOCATION "${NEUME_SDK_LIBRARY}"
    INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_LIST_DIR}/../../../crates/neume-sdk/include")

if(APPLE)
    find_package(Iconv REQUIRED)
    target_link_libraries(neume_sdk INTERFACE Iconv::Iconv)
elseif(WIN32)
    target_link_libraries(neume_sdk INTERFACE advapi32 bcrypt ntdll userenv ws2_32 dbghelp)
else()
    find_package(Threads REQUIRED)
    target_link_libraries(neume_sdk INTERFACE Threads::Threads "${CMAKE_DL_LIBS}" m)
endif()
