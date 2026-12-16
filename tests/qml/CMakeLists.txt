# QML tests: cmake -S tests/qml -B target/qml-tests && cmake --build target/qml-tests
#            QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software target/qml-tests/qml-tests -input tests/qml
cmake_minimum_required(VERSION 3.16)
project(gambito-qml-tests CXX)
find_package(Qt6 REQUIRED COMPONENTS Quick QuickTest)
set(CMAKE_AUTOMOC ON)
add_executable(qml-tests main.cpp)
target_link_libraries(qml-tests Qt6::Quick Qt6::QuickTest)
