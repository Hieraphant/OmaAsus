cmake_minimum_required(VERSION 3.22)
project(OmaAsusQtHarness VERSION 0.1.0 LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
include(CTest)
find_package(Qt6 6.5 REQUIRED COMPONENTS Quick Widgets DBus)
find_program(CARGO cargo REQUIRED)
option(ENABLE_PLASMA "Use installed LayerShellQt and KF6GlobalAccel" ON)

# The Rust archive lives in the build tree. No crates.io access or Qt binding
# generator is required. Keep test and release builds in separate directories.
set(CARGO_ARGS --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/core/Cargo.toml"
    --locked --offline --target-dir "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(RUST_MODE debug)
if(CMAKE_BUILD_TYPE MATCHES "^(Release|RelWithDebInfo|MinSizeRel)$")
    set(RUST_MODE release)
    set(RUST_FLAGS --release)
endif()
set(RUST_LIB "${CMAKE_CURRENT_BINARY_DIR}/cargo/${RUST_MODE}/libfa617_sim.a")
add_custom_command(OUTPUT "${RUST_LIB}"
    COMMAND "${CARGO}" build ${CARGO_ARGS} ${RUST_FLAGS}
    DEPENDS core/Cargo.toml core/Cargo.lock core/src/lib.rs VERBATIM)
add_custom_target(simulation DEPENDS "${RUST_LIB}")

add_library(harness STATIC desktop/launcher.h desktop/session.cpp desktop/plasma.cpp)
add_dependencies(harness simulation)
target_include_directories(harness PUBLIC desktop core)
target_link_libraries(harness PUBLIC Qt6::Quick Qt6::Widgets Qt6::DBus
    PRIVATE "${RUST_LIB}" ${CMAKE_DL_LIBS})
if(ENABLE_PLASMA)
    find_package(LayerShellQt 6.3 QUIET)
    find_package(KF6GlobalAccel QUIET)
    if(TARGET LayerShellQt::Interface)
        target_compile_definitions(harness PRIVATE HAVE_LAYER_SHELL_QT)
        target_link_libraries(harness PRIVATE LayerShellQt::Interface)
        message(STATUS "Quick placement via LayerShellQt")
    else()
        message(STATUS "LayerShellQt unavailable. Wayland will choose Quick placement.")
    endif()
    if(TARGET KF6::GlobalAccel)
        target_compile_definitions(harness PRIVATE HAVE_KGLOBALACCEL)
        target_link_libraries(harness PRIVATE KF6::GlobalAccel)
        message(STATUS "Keyboard shortcut via KGlobalAccel")
    else()
        message(STATUS "KF6GlobalAccel unavailable. Desktop can bind --toggle.")
    endif()
endif()

function(add_surface target main)
    add_executable(${target} ${main})
    target_link_libraries(${target} PRIVATE harness)
    qt_add_resources(${target} embedded PREFIX "/" FILES
        qml/Shell.qml qml/Palette.qml qml/qmldir qml/JadeButton.qml
        qml/Choice.qml qml/RangeRow.qml qml/Dashboard.qml qml/History.qml
        qml/Settings.qml qml/DevicePage.qml
        resources/omaasus.svg resources/dashboard.svg resources/processor.svg
        resources/graphics.svg resources/cooling.svg resources/asus.svg
        resources/settings.svg resources/quick.svg resources/expand.svg resources/close.svg)
endfunction()
add_surface(omaasus-qt desktop/main.cpp)
if(BUILD_TESTING)
    find_package(Qt6 6.5 REQUIRED COMPONENTS Test)
    add_surface(harness-test tests/smoke.cpp)
    target_link_libraries(harness-test PRIVATE Qt6::Test)
    add_test(NAME simulation COMMAND "${CARGO}" test ${CARGO_ARGS})
    add_test(NAME windows COMMAND harness-test)
    set_tests_properties(windows PROPERTIES TIMEOUT 60
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;DBUS_SESSION_BUS_ADDRESS=disabled:")
    find_program(SESSION_BUS dbus-run-session)
    find_program(GDBUS gdbus)
    if(SESSION_BUS AND GDBUS)
        add_test(NAME launcher COMMAND "${SESSION_BUS}" -- sh
            "${CMAKE_CURRENT_SOURCE_DIR}/tests/launcher.sh" $<TARGET_FILE:omaasus-qt>)
        # A sandbox can deny local sockets before dbus-run-session starts the app.
        # Keep failures from the application itself visible.
        set_tests_properties(launcher PROPERTIES TIMEOUT 60
            SKIP_REGULAR_EXPRESSION "dbus-daemon.*Failed to open socket: Operation not permitted"
            ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
    endif()
endif()
