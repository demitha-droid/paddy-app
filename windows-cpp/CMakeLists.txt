cmake_minimum_required(VERSION 3.20)
project(PaddyStoreCpp LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

# Vendored SQLite3 amalgamation (standard SQLite, no SQLCipher)
add_library(sqlite3_amalg STATIC
    third_party/sqlite3.c
)
target_include_directories(sqlite3_amalg PUBLIC third_party)
target_compile_definitions(sqlite3_amalg PUBLIC
    SQLITE_THREADSAFE=1
    SQLITE_ENABLE_FTS5=0
)
if(MINGW)
    target_compile_options(sqlite3_amalg PRIVATE -O2 -w)
endif()

# Embed ../firebase-config.json (or example fallback) into generated header at build time
set(FB_LIVE_CFG "${CMAKE_CURRENT_SOURCE_DIR}/../firebase-config.json")
set(FB_EXAMPLE_CFG "${CMAKE_CURRENT_SOURCE_DIR}/../firebase-config.example.json")
if(EXISTS "${FB_LIVE_CFG}")
    set(FB_SRC_CFG "${FB_LIVE_CFG}")
else()
    set(FB_SRC_CFG "${FB_EXAMPLE_CFG}")
endif()
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${FB_LIVE_CFG}" "${FB_EXAMPLE_CFG}")
file(READ "${FB_SRC_CFG}" FB_CFG_CONTENT)
set(FB_GEN_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated")
file(MAKE_DIRECTORY "${FB_GEN_DIR}")
file(WRITE "${FB_GEN_DIR}/embedded_firebase_config.hpp"
"#pragma once\nnamespace ps::firebase_embedded {\ninline constexpr const char* CONFIG_JSON = R\"PSCFG(${FB_CFG_CONTENT})PSCFG\";\n}\n")

# Core logic library shared by GUI app and unit tests
add_library(paddy_core STATIC
    src/formatters.cpp
    src/validation.cpp
    src/backup.cpp
    src/db.cpp
    src/winhttp.cpp
    src/auto_translate.cpp
    src/firebase.cpp
)
target_include_directories(paddy_core PUBLIC src third_party "${FB_GEN_DIR}")
target_compile_definitions(paddy_core PUBLIC UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
target_link_libraries(paddy_core PUBLIC sqlite3_amalg bcrypt winhttp)
if(MINGW)
    target_compile_options(paddy_core PRIVATE -Wall -Wextra -Wno-unused-parameter -O2)
endif()

# Compile Windows resource file via custom command to avoid windres splitting paths with spaces
set(APP_RC_OBJ "${CMAKE_CURRENT_BINARY_DIR}/app_rc.obj")
add_custom_command(
    OUTPUT "${APP_RC_OBJ}"
    COMMAND "${CMAKE_RC_COMPILER}" -O coff app.rc -o "${APP_RC_OBJ}"
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}/res"
    DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/res/app.rc" "${CMAKE_CURRENT_SOURCE_DIR}/res/app.ico"
    COMMENT "Compiling app.rc"
)

# Main GUI executable (Pure Win32 + Direct2D + DirectWrite)
add_executable(PaddyStoreCpp WIN32
    src/main.cpp
    src/d2d_app.cpp
    src/win32_dialogs.cpp
    "${APP_RC_OBJ}"
)
set_source_files_properties("${APP_RC_OBJ}" PROPERTIES EXTERNAL_OBJECT TRUE GENERATED TRUE)
target_link_libraries(PaddyStoreCpp PRIVATE
    paddy_core
    d2d1
    dwrite
    dwmapi
    comdlg32
    ole32
    shell32
    uuid
    user32
    gdi32
    comctl32
)
if(MINGW)
    target_compile_options(PaddyStoreCpp PRIVATE -Wall -Wextra -Wno-unused-parameter -O2)
    target_link_options(PaddyStoreCpp PRIVATE -static-libgcc -static-libstdc++ -static -mwindows)
endif()

# Native Win32 installer executable
if(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/installer/main.cpp")
    add_executable(PaddyStoreCppSetup WIN32
        installer/main.cpp
        "${APP_RC_OBJ}"
    )
    target_compile_definitions(PaddyStoreCppSetup PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
    target_link_libraries(PaddyStoreCppSetup PRIVATE
        ole32
        shell32
        uuid
        user32
        gdi32
        comctl32
        comdlg32
    )
    if(MINGW)
        target_compile_options(PaddyStoreCppSetup PRIVATE -O2)
        target_link_options(PaddyStoreCppSetup PRIVATE -static-libgcc -static-libstdc++ -static -mwindows)
    endif()
endif()

# Unit tests
enable_testing()
add_executable(paddy_cpp_tests
    tests/test_main.cpp
)
target_link_libraries(paddy_cpp_tests PRIVATE paddy_core)
if(MINGW)
    target_compile_options(paddy_cpp_tests PRIVATE -Wall -Wextra -Wno-unused-parameter -O2)
    target_link_options(paddy_cpp_tests PRIVATE -static-libgcc -static-libstdc++ -static)
endif()
add_test(NAME paddy_cpp_tests COMMAND paddy_cpp_tests)
