cmake_minimum_required(VERSION 3.20)
include(${CMAKE_SOURCE_DIR}/Version.cmake)
project(WinMcBopomofo VERSION ${WINMCBOPOMOFO_VERSION_CORE} LANGUAGES CXX C)

set(WINMCBOPOMOFO_GENERATED_DIR "${CMAKE_BINARY_DIR}/generated")
set(WINMCBOPOMOFO_VERSION_RC "${WINMCBOPOMOFO_GENERATED_DIR}/WinMcBopomofoVersion.rcinc")
execute_process(
    COMMAND
        ${CMAKE_COMMAND}
        -DINPUT_VERSION_FILE=${CMAKE_SOURCE_DIR}/Version.cmake
        -DOUTPUT_RC_FILE=${WINMCBOPOMOFO_VERSION_RC}
        -DOUTPUT_METADATA_FILE=${WINMCBOPOMOFO_GENERATED_DIR}/version.json
        -P ${CMAKE_SOURCE_DIR}/cmake/GenerateVersionRc.cmake
    COMMAND_ERROR_IS_FATAL ANY
)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Configure output directories
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib)

# Common settings for MSVC
if(MSVC)
    add_compile_options(/W4 /WX- /EHsc /utf-8 /FS /GR)
    add_definitions(-D_CRT_SECURE_NO_WARNINGS -DNOMINMAX)

    # Use Static CRT (/MT) for Release builds to avoid VCRUNTIME140.dll dependency issues in COM host processes
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
endif()

# Add external dependencies first
set(BUILD_TESTING OFF CACHE BOOL "Disable third-party tests by default" FORCE)
set(ENABLE_GETTEXT OFF CACHE BOOL "Disable Gettext for OpenCC" FORCE)
set(BUILD_SHARED_LIBS OFF CACHE BOOL "Build OpenCC as static" FORCE)
set(USE_SYSTEM_DARTS OFF CACHE BOOL "Use bundled darts" FORCE)
set(USE_SYSTEM_MARISA OFF CACHE BOOL "Use bundled marisa" FORCE)
set(USE_SYSTEM_TINYXML2 OFF CACHE BOOL "Use bundled tinyxml2" FORCE)
set(BUILD_DOCUMENTATION OFF CACHE BOOL "Do not build OpenCC docs" FORCE)
set(ENABLE_GTEST ON CACHE BOOL "Enable GTest" FORCE)

include(${CMAKE_SOURCE_DIR}/cmake/RustCore.cmake)

# Skip OpenCC dictionary building for cross-compilation
option(SKIP_OPENCC_DICT "Skip OpenCC dictionary building (useful for cross-compilation)" OFF)

add_subdirectory(third_party/OpenCC EXCLUDE_FROM_ALL)

set(BUILD_TESTING ON CACHE BOOL "Enable project tests" FORCE)
enable_testing()
add_subdirectory(src)

# Add tests
add_test(NAME VersionMetadataTest COMMAND ${CMAKE_COMMAND}
    -DVERSION_GENERATOR=${CMAKE_SOURCE_DIR}/cmake/GenerateVersionRc.cmake
    -DTEST_ROOT=${CMAKE_BINARY_DIR}/version-tests
    -P ${CMAKE_SOURCE_DIR}/tests/VersionMetadataTest.cmake)
add_executable(CandidateWindowTest tests/test_candidate_window.cpp src/Server/CandidateWindow.cpp src/Client/Globals.cpp src/Common/UTFHelper.cpp)
target_include_directories(CandidateWindowTest PRIVATE ${CMAKE_SOURCE_DIR}/src/Server ${CMAKE_SOURCE_DIR}/src/Client ${CMAKE_SOURCE_DIR}/src/Common ${CMAKE_SOURCE_DIR}/src/Server/Engine)
target_link_libraries(CandidateWindowTest PRIVATE Common user32 gdi32 d2d1 dwrite advapi32 ole32 shell32)
add_test(NAME CandidateWindowTest COMMAND CandidateWindowTest)

# Add BugReproTest
add_executable(BugReproTest 
    tests/BugReproTest.cpp 
    src/Server/InputController.cpp
    src/Server/WindowsKeyBridge.cpp
)
target_include_directories(BugReproTest PRIVATE 
    ${CMAKE_SOURCE_DIR}/src/Client 
    ${CMAKE_SOURCE_DIR}/src/Common 
    ${CMAKE_SOURCE_DIR}/src/Server/Engine
    ${CMAKE_SOURCE_DIR}/src/Server
    ${CMAKE_SOURCE_DIR}/third_party/OpenCC/src
    ${CMAKE_SOURCE_DIR}/third_party/OpenCC/deps/googletest-1.15.0/googletest/include
)
target_link_libraries(BugReproTest PRIVATE 
    McBopomofoEngine 
    Common 
    libopencc 
    gtest_main
    shell32
    icuuc
    icuin
)
add_test(NAME BugReproTest COMMAND BugReproTest)

add_executable(CandidateUsageTest tests/CandidateUsageTest.cpp)
target_include_directories(CandidateUsageTest PRIVATE
    ${CMAKE_SOURCE_DIR}/third_party/OpenCC/deps/googletest-1.15.0/googletest/include)
target_link_libraries(CandidateUsageTest PRIVATE McBopomofoEngine Common gtest_main shell32 icuuc icuin)
add_test(NAME CandidateUsageTest COMMAND CandidateUsageTest)

add_executable(MigratedFeaturesTest tests/MigratedFeaturesTest.cpp)
target_include_directories(MigratedFeaturesTest PRIVATE
    ${CMAKE_SOURCE_DIR}/third_party/OpenCC/deps/googletest-1.15.0/googletest/include)
target_link_libraries(MigratedFeaturesTest PRIVATE McBopomofoEngine Common gtest_main shell32 icuuc icuin)
add_test(NAME MigratedFeaturesTest COMMAND MigratedFeaturesTest)

# Upstream engine tests. Upstream builds them as C++17, where u8 literals are
# char. They read data.txt from the working directory and skip without it.
set(ENGINE_DIR ${CMAKE_SOURCE_DIR}/src/Server/Engine)
add_executable(EngineTest
    ${ENGINE_DIR}/AssociatedPhrasesV2Test.cpp
    ${ENGINE_DIR}/ByteBlockBackedDictionaryTest.cpp
    ${ENGINE_DIR}/McBopomofoLMTest.cpp
    ${ENGINE_DIR}/MemoryMappedFileTest.cpp
    ${ENGINE_DIR}/ParselessLMTest.cpp
    ${ENGINE_DIR}/ParselessPhraseDBTest.cpp
    ${ENGINE_DIR}/PhraseReplacementMapTest.cpp
    ${ENGINE_DIR}/UTF8HelperTest.cpp
    ${ENGINE_DIR}/UserOverrideModelTest.cpp
    ${ENGINE_DIR}/UserPhrasesLMTest.cpp
    ${ENGINE_DIR}/VariantAnnotatorTest.cpp
    ${ENGINE_DIR}/Mandarin/MandarinTest.cpp
    ${ENGINE_DIR}/gramambular2/reading_grid_test.cpp)
set_target_properties(EngineTest PROPERTIES CXX_STANDARD 17)
target_link_libraries(EngineTest PRIVATE McBopomofoEngine gtest_main icuuc icuin)
add_test(NAME EngineTest COMMAND EngineTest WORKING_DIRECTORY ${CMAKE_SOURCE_DIR}/data)

add_executable(DictionaryDataTest tests/DictionaryDataTest.cpp tests/UserPhraseFilesTest.cpp)
set_target_properties(DictionaryDataTest PROPERTIES CXX_STANDARD 17)
target_compile_definitions(DictionaryDataTest PRIVATE WINMCBOPOMOFO_DATA_DIR="${CMAKE_SOURCE_DIR}/data")
target_link_libraries(DictionaryDataTest PRIVATE McBopomofoEngine gtest_main icuuc icuin)
add_test(NAME DictionaryDataTest COMMAND DictionaryDataTest)

# Needs an installed server, so it is not registered with CTest.
add_executable(InstalledSmokeTest tests/InstalledSmokeTest.cpp)
target_link_libraries(InstalledSmokeTest PRIVATE Common)

add_executable(IpcTest tests/IpcTest.cpp)
target_include_directories(IpcTest PRIVATE ${CMAKE_SOURCE_DIR}/src/Common ${CMAKE_SOURCE_DIR}/third_party/OpenCC/deps/googletest-1.15.0/googletest/include)
target_link_libraries(IpcTest PRIVATE Common gtest_main)
add_test(NAME IpcTest COMMAND IpcTest)

add_executable(ShiftKeyStateTest tests/ShiftKeyStateTest.cpp)
target_include_directories(ShiftKeyStateTest PRIVATE ${CMAKE_SOURCE_DIR}/src/Client)
target_link_libraries(ShiftKeyStateTest PRIVATE gtest_main)
add_test(NAME ShiftKeyStateTest COMMAND ShiftKeyStateTest)

add_executable(NativeAsciiPolicyTest tests/NativeAsciiPolicyTest.cpp)
target_include_directories(NativeAsciiPolicyTest PRIVATE ${CMAKE_SOURCE_DIR}/src/Client ${CMAKE_SOURCE_DIR}/src/Common)
target_link_libraries(NativeAsciiPolicyTest PRIVATE gtest_main)
add_test(NAME NativeAsciiPolicyTest COMMAND NativeAsciiPolicyTest)

add_executable(ConfigControlStateTest
    tests/ConfigControlStateTest.cpp
    src/ConfigApp/ControlState.cpp)
target_include_directories(ConfigControlStateTest PRIVATE
    ${CMAKE_SOURCE_DIR}/src/ConfigApp
    ${CMAKE_SOURCE_DIR}/third_party/OpenCC/deps/googletest-1.15.0/googletest/include)
target_link_libraries(ConfigControlStateTest PRIVATE gtest_main user32)
add_test(NAME ConfigControlStateTest COMMAND ConfigControlStateTest)

add_executable(PipeTest tests/PipeTest.cpp)
target_include_directories(PipeTest PRIVATE ${CMAKE_SOURCE_DIR}/src/Common ${CMAKE_SOURCE_DIR}/third_party/OpenCC/deps/googletest-1.15.0/googletest/include)
target_link_libraries(PipeTest PRIVATE Common gtest_main)
add_test(NAME PipeTest COMMAND PipeTest)

add_executable(InputMacroTest
    tests/InputMacroTest.cpp
    src/Server/InputMacro.cpp)
target_include_directories(InputMacroTest PRIVATE
    ${CMAKE_SOURCE_DIR}/src/Server
    ${CMAKE_SOURCE_DIR}/src/Common
    ${CMAKE_SOURCE_DIR}/third_party/OpenCC/deps/googletest-1.15.0/googletest/include)
target_link_libraries(InputMacroTest PRIVATE McBopomofoCoreRs gtest_main icuuc icuin)
add_dependencies(InputMacroTest McBopomofoCoreRsBuild)
add_test(NAME InputMacroTest COMMAND InputMacroTest)
