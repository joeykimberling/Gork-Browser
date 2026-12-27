cmake_minimum_required(VERSION 3.20)
project(gork_backend LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

option(GORK_USE_STUB_WEBKIT "Build stub gork_engine_wk without a WebKit SDK" ON)
set(GORK_WEBKIT_SDK_DIR "" CACHE PATH "Upstream WebKit PORT=Win SDK root (include/ + lib/)")

# Windows CI restores the keyed SDK and passes -DGORK_WEBKIT_SDK_DIR without
# flipping the stub option. Prefer the real plugin whenever an SDK root is set.
if(NOT GORK_WEBKIT_SDK_DIR STREQUAL "")
    set(GORK_USE_STUB_WEBKIT OFF)
    message(STATUS "GORK_WEBKIT_SDK_DIR is set; building real WebKit plugin")
endif()

if(NOT GORK_USE_STUB_WEBKIT AND GORK_WEBKIT_SDK_DIR STREQUAL "")
    message(FATAL_ERROR "Set -DGORK_WEBKIT_SDK_DIR=<path> or -DGORK_USE_STUB_WEBKIT=ON")
endif()

if(MSVC)
    add_compile_options(/W4 /permissive- /utf-8)
else()
    add_compile_options(-Wall -Wextra -Wpedantic)
endif()

set(GORK_CORE_SOURCES
    core/settings.cpp
    core/tab_sleep.cpp
    core/memory_config.cpp
    core/profile_store.cpp
    core/crash_dump.cpp
    core/adblock.cpp
    core/engine_loader.cpp
    core/backend.cpp
)

add_library(gork_backend SHARED ${GORK_CORE_SOURCES})
target_include_directories(gork_backend
    PUBLIC
        ${CMAKE_CURRENT_SOURCE_DIR}/include
        ${CMAKE_CURRENT_SOURCE_DIR}/core
)
target_compile_definitions(gork_backend PRIVATE GORK_BACKEND_EXPORTS)
if(WIN32)
    target_link_libraries(gork_backend PRIVATE dbghelp)
endif()
if(UNIX)
    target_link_libraries(gork_backend PRIVATE dl)
    target_link_options(gork_backend PRIVATE -rdynamic)
endif()

add_library(gork_engine_wk SHARED
    engine_wk/engine_plugin.cpp
    core/adblock.cpp
    core/memory_config.cpp
)
target_include_directories(gork_engine_wk
    PRIVATE
        ${CMAKE_CURRENT_SOURCE_DIR}/include
        ${CMAKE_CURRENT_SOURCE_DIR}/core
        ${CMAKE_CURRENT_SOURCE_DIR}/engine_wk
)
target_compile_definitions(gork_engine_wk PRIVATE GORK_ENGINE_EXPORTS)

if(GORK_USE_STUB_WEBKIT)
    target_sources(gork_engine_wk PRIVATE engine_wk/stub_webkit.cpp)
    target_compile_definitions(gork_engine_wk PRIVATE GORK_USE_STUB_WEBKIT=1)
else()
    target_sources(gork_engine_wk PRIVATE engine_wk/real_webkit.cpp)
    target_include_directories(gork_engine_wk PRIVATE ${GORK_WEBKIT_SDK_DIR}/include)
    if(WIN32)
        target_link_directories(gork_engine_wk PRIVATE ${GORK_WEBKIT_SDK_DIR}/lib)
        target_link_libraries(gork_engine_wk PRIVATE WebKit2)
        if(EXISTS "${GORK_WEBKIT_SDK_DIR}/lib/JavaScriptCore.lib")
            target_link_libraries(gork_engine_wk PRIVATE JavaScriptCore)
            target_compile_definitions(gork_engine_wk PRIVATE GORK_HAS_JAVASCRIPTCORE_LIB=1)
        endif()
    endif()
endif()

add_library(gork_core_objects OBJECT
    core/settings.cpp
    core/tab_sleep.cpp
    core/memory_config.cpp
    core/profile_store.cpp
    core/crash_dump.cpp
    core/adblock.cpp
)
target_include_directories(gork_core_objects PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/core)
if(WIN32)
    target_link_libraries(gork_core_objects PRIVATE dbghelp)
endif()

add_executable(gork_core_tests tests/core_tests.cpp)
target_link_libraries(gork_core_tests PRIVATE gork_core_objects)
if(WIN32)
    target_link_libraries(gork_core_tests PRIVATE dbghelp)
endif()

add_executable(gork_backend_lifecycle_tests tests/backend_lifecycle_tests.cpp)
target_include_directories(gork_backend_lifecycle_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_link_libraries(gork_backend_lifecycle_tests PRIVATE gork_backend)

add_executable(gork_adblock_tests tests/adblock_tests.cpp)
target_include_directories(gork_adblock_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_link_libraries(gork_adblock_tests PRIVATE gork_backend)

add_executable(gork_reload_callback_tests tests/reload_callback_tests.cpp)
target_include_directories(gork_reload_callback_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_link_libraries(gork_reload_callback_tests PRIVATE gork_backend)

add_executable(gork_extract_page_context_tests tests/extract_page_context_tests.cpp)
target_include_directories(gork_extract_page_context_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_link_libraries(gork_extract_page_context_tests PRIVATE gork_backend)

add_executable(gork_autofill_tests tests/autofill_tests.cpp)
target_include_directories(gork_autofill_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_link_libraries(gork_autofill_tests PRIVATE gork_backend)

add_executable(gork_navigation_callback_tests tests/navigation_callback_tests.cpp)
target_include_directories(gork_navigation_callback_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_link_libraries(gork_navigation_callback_tests PRIVATE gork_backend)

add_executable(gork_security_polish_tests tests/security_polish_tests.cpp)
target_include_directories(gork_security_polish_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/engine_wk)
# Test-only stub plugin. Named gork_engine_stub so CI packaging cannot pick it
# up as the production gork_engine_wk.dll.
add_library(gork_engine_stub SHARED
    engine_wk/engine_plugin.cpp
    engine_wk/stub_webkit.cpp
    core/adblock.cpp
    core/memory_config.cpp
)
target_include_directories(gork_engine_stub
    PRIVATE
        ${CMAKE_CURRENT_SOURCE_DIR}/include
        ${CMAKE_CURRENT_SOURCE_DIR}/core
        ${CMAKE_CURRENT_SOURCE_DIR}/engine_wk
)
target_compile_definitions(gork_engine_stub PRIVATE GORK_ENGINE_EXPORTS GORK_USE_STUB_WEBKIT=1)
set_target_properties(gork_engine_stub PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/tests/stub_engine
    LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/tests/stub_engine
    ARCHIVE_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib
)

if(UNIX)
    target_link_libraries(gork_engine_wk PRIVATE pthread)
    target_link_libraries(gork_engine_stub PRIVATE pthread)
    target_link_libraries(gork_backend_lifecycle_tests PRIVATE dl pthread)
    target_link_libraries(gork_adblock_tests PRIVATE dl pthread)
    target_link_libraries(gork_reload_callback_tests PRIVATE dl pthread)
    target_link_libraries(gork_extract_page_context_tests PRIVATE dl pthread)
    target_link_libraries(gork_autofill_tests PRIVATE dl pthread)
    target_link_libraries(gork_navigation_callback_tests PRIVATE dl pthread)
endif()

enable_testing()
add_test(NAME gork_core_tests COMMAND gork_core_tests)
add_test(NAME gork_backend_lifecycle_tests COMMAND gork_backend_lifecycle_tests)
add_test(NAME gork_adblock_tests COMMAND gork_adblock_tests)
add_test(NAME gork_reload_callback_tests COMMAND gork_reload_callback_tests)
add_test(NAME gork_extract_page_context_tests COMMAND gork_extract_page_context_tests)
add_test(NAME gork_autofill_tests COMMAND gork_autofill_tests)
add_test(NAME gork_navigation_callback_tests COMMAND gork_navigation_callback_tests)
add_test(NAME gork_security_polish_tests COMMAND gork_security_polish_tests)
set(GORK_STUB_ENGINE_TEST_ENV "GORK_ENGINE_DLL=$<TARGET_FILE:gork_engine_stub>")
foreach(gork_engine_test
        gork_backend_lifecycle_tests
        gork_adblock_tests
        gork_reload_callback_tests
        gork_extract_page_context_tests
        gork_autofill_tests
        gork_navigation_callback_tests)
    add_dependencies(${gork_engine_test} gork_engine_stub)
    set_tests_properties(${gork_engine_test} PROPERTIES
        WORKING_DIRECTORY ${CMAKE_BINARY_DIR}/bin
        ENVIRONMENT "${GORK_STUB_ENGINE_TEST_ENV}"
    )
endforeach()

set_target_properties(gork_backend gork_engine_wk PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin
    LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin
    ARCHIVE_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib
)
