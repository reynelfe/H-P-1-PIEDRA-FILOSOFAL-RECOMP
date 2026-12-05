add_library(hp1_runtime STATIC
    core/version.cpp
)

target_include_directories(hp1_runtime PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}
)

target_compile_features(hp1_runtime PUBLIC cxx_std_20)

if(MSVC)
    target_compile_options(hp1_runtime PRIVATE /W4 /WX /permissive-)
else()
    target_compile_options(hp1_runtime PRIVATE
        -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror
    )
endif()
