add_executable(McBopomofoConfig main.cpp ControlState.cpp ControlState.h resource.h McBopomofoConfig.rc)
target_include_directories(McBopomofoConfig PRIVATE ${CMAKE_SOURCE_DIR}/src/Common ${CMAKE_SOURCE_DIR}/src/Server ${WINMCBOPOMOFO_GENERATED_DIR})
target_link_libraries(McBopomofoConfig PRIVATE Common McBopomofoCoreRs icuuc icuin Comctl32 UxTheme)
add_dependencies(McBopomofoConfig McBopomofoCoreRsBuild)
if(MSVC)
    target_compile_options(McBopomofoConfig PRIVATE /utf-8)
endif()
set_target_properties(McBopomofoConfig PROPERTIES 
    OUTPUT_NAME "McBopomofoConfig"
    WIN32_EXECUTABLE TRUE
)
