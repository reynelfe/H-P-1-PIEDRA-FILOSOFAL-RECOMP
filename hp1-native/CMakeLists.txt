cmake_minimum_required(VERSION 3.24)

project(hp1_native VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

# El runtime jugable se construye en la fase 3. En fase 0 solo existe el
# esqueleto y la herramienta Rust (Cargo).
add_subdirectory(runtime)
