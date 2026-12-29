# Builds the Rust crate in rust/ and exposes it as the McBopomofoCoreRs target.

find_program(CARGO_EXECUTABLE cargo HINTS "$ENV{USERPROFILE}/.cargo/bin" REQUIRED)

if(CMAKE_CXX_COMPILER_ARCHITECTURE_ID STREQUAL "x64")
    set(RUST_TARGET x86_64-pc-windows-msvc)
elseif(CMAKE_CXX_COMPILER_ARCHITECTURE_ID STREQUAL "X86")
    set(RUST_TARGET i686-pc-windows-msvc)
elseif(CMAKE_CXX_COMPILER_ARCHITECTURE_ID STREQUAL "ARM64")
    set(RUST_TARGET aarch64-pc-windows-msvc)
else()
    message(FATAL_ERROR "No Rust target for architecture '${CMAKE_CXX_COMPILER_ARCHITECTURE_ID}'")
endif()

set(RUST_SOURCE_DIR ${CMAKE_SOURCE_DIR}/rust)
set(RUST_TARGET_DIR ${CMAKE_BINARY_DIR}/rust)
set(RUST_CORE_LIBRARY ${RUST_TARGET_DIR}/${RUST_TARGET}/release/mcbopomofo_core.lib)
file(GLOB_RECURSE RUST_SOURCES CONFIGURE_DEPENDS ${RUST_SOURCE_DIR}/src/*.rs)

# Runs inside rust/ so that Cargo picks up rust/.cargo/config.toml.
add_custom_command(
    OUTPUT ${RUST_CORE_LIBRARY}
    COMMAND ${CARGO_EXECUTABLE} build --release --locked
        --target ${RUST_TARGET} --target-dir ${RUST_TARGET_DIR}
    WORKING_DIRECTORY ${RUST_SOURCE_DIR}
    DEPENDS ${RUST_SOURCES}
        ${RUST_SOURCE_DIR}/Cargo.toml
        ${RUST_SOURCE_DIR}/Cargo.lock
        ${RUST_SOURCE_DIR}/rust-toolchain.toml
        ${RUST_SOURCE_DIR}/.cargo/config.toml
    COMMENT "Building Rust core for ${RUST_TARGET}"
    VERBATIM
)
add_custom_target(McBopomofoCoreRsBuild DEPENDS ${RUST_CORE_LIBRARY})

add_library(McBopomofoCoreRs STATIC IMPORTED GLOBAL)
add_dependencies(McBopomofoCoreRs McBopomofoCoreRsBuild)
set_target_properties(McBopomofoCoreRs PROPERTIES
    IMPORTED_LOCATION ${RUST_CORE_LIBRARY}
    # System libraries required by the Rust standard library.
    INTERFACE_LINK_LIBRARIES "kernel32;ntdll;userenv;ws2_32;dbghelp;synchronization"
)
