cmake_minimum_required(VERSION 3.22)
project(OmaAsusQtHarness VERSION 0.1.0 LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
include(CTest)
find_package(Qt6 6.5 REQUIRED COMPONENTS Quick Widgets DBus)
find_program(CARGO cargo REQUIRED)
option(ENABLE_PLASMA "Use installed LayerShellQt and KF6GlobalAccel" ON)

# Cargo owns Rust dependency tracking. Build its static library once for all
# Qt targets, using the same profile and target directory for tests.
set(CARGO_ARGS --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/core/Cargo.toml"
    --target-dir "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(RUST_MODE debug)
if(CMAKE_BUILD_TYPE MATCHES "^(Release|RelWithDebInfo|MinSizeRel)$")
    set(RUST_MODE release)
    set(RUST_FLAGS --release)
endif()
set(RUST_LIB "${CMAKE_CURRENT_BINARY_DIR}/cargo/${RUST_MODE}/libomaasus_qt.a")
add_custom_target(telemetry
    COMMAND "${CARGO}" build ${CARGO_ARGS} ${RUST_FLAGS}
    BYPRODUCTS "${RUST_LIB}" VERBATIM)

add_library(harness STATIC desktop/launcher.h desktop/historyplot.cpp desktop/profiles.cpp desktop/execution.cpp desktop/simulateddevice.cpp desktop/session.cpp desktop/plasma.cpp)
add_dependencies(harness telemetry)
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

# Keep the local qmldir and stable qrc URLs. Compile the JS and QML once
# for the release and all test surfaces, with no writable cache dependency.
set(SURFACE_FILES
        qml/Shell.qml qml/Palette.qml qml/JadeButton.qml
        qml/Choice.qml qml/RangeRow.qml qml/Trend.qml qml/Dashboard.qml qml/History.qml qml/Readings.js
        qml/Card.qml qml/Note.qml qml/Metric.qml qml/Actions.qml qml/ExecutionStatus.qml qml/Pick.qml qml/Input.qml
        qml/Requests.js qml/Processor.qml qml/Power.qml qml/Graphics.qml
        qml/Cooling.qml qml/Curve.qml qml/Asus.qml
        qml/Setup.qml qml/SavedRows.qml qml/ProfilePanel.qml qml/Settings.qml qml/QuickSettings.qml qml/DevicePage.qml qml/Sections.qml qml/Meter.qml)
add_library(surface OBJECT)
target_link_libraries(surface PRIVATE Qt6::Quick)
if(TARGET Qt6::qmlcachegen)
    foreach(file IN LISTS SURFACE_FILES)
        set(output "${CMAKE_CURRENT_BINARY_DIR}/${file}.cpp")
        list(APPEND resource_paths "/${file}")
        add_custom_command(OUTPUT "${output}"
            COMMAND Qt6::qmlcachegen --only-bytecode --resource-path "/${file}"
                -o "${output}" "${CMAKE_CURRENT_SOURCE_DIR}/${file}"
            DEPENDS "${file}" Qt6::qmlcachegen VERBATIM)
        target_sources(surface PRIVATE "${output}")
    endforeach()
    add_custom_command(OUTPUT qmlcache_loader.cpp
        COMMAND Qt6::qmlcachegen --resource-name cached_surface
            -o qmlcache_loader.cpp ${resource_paths}
        DEPENDS CMakeLists.txt Qt6::qmlcachegen VERBATIM)
    target_sources(surface PRIVATE "${CMAKE_CURRENT_BINARY_DIR}/qmlcache_loader.cpp")
endif()
qt_add_resources(surface embedded PREFIX "/" FILES
        ${SURFACE_FILES} qml/qmldir
        resources/omaasus.svg resources/dashboard.svg resources/processor.svg
        resources/graphics.svg resources/cooling.svg resources/asus.svg
        resources/settings.svg resources/quick.svg resources/expand.svg resources/close.svg)

function(add_surface target main)
    add_executable(${target} ${main})
    target_link_libraries(${target} PRIVATE harness surface)
endfunction()
add_surface(omaasus-qt desktop/main.cpp)
if(BUILD_TESTING)
    find_package(Qt6 6.5 REQUIRED COMPONENTS Test)
    # Loaded only by the isolated virtual benchmark, never installed.
    add_library(qhframe MODULE tests/observe.cpp)
    target_link_libraries(qhframe PRIVATE Qt6::Quick)
    set_target_properties(qhframe PROPERTIES LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/generic")
    add_executable(profiles-test tests/profiles.cpp)
    target_link_libraries(profiles-test PRIVATE harness Qt6::Test)
    add_test(NAME profiles COMMAND profiles-test)
    add_surface(mock-test tests/mock.cpp)
    target_link_libraries(mock-test PRIVATE Qt6::Test)
    add_test(NAME hardware-mock COMMAND mock-test)
    set_tests_properties(hardware-mock PROPERTIES TIMEOUT 90
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;DBUS_SESSION_BUS_ADDRESS=disabled:")
    add_surface(harness-test tests/smoke.cpp)
    target_link_libraries(harness-test PRIVATE Qt6::Test)
    # The workload drives the same entry point as the release. The driver
    # and its measurement protocol never enter the distributed executable.
    add_surface(workload desktop/main.cpp)
    target_sources(workload PRIVATE tests/workload.cpp)
    set_target_properties(workload PROPERTIES EXCLUDE_FROM_ALL YES)
    add_surface(desktop-test tests/desktop.cpp)
    target_link_libraries(desktop-test PRIVATE Qt6::Test)
    # Reuse the same dialog assertions with a process-local shortcut registry.
    # The real Plasma adapter stays in desktop-test and the distributed binary.
    add_surface(recorder-test tests/desktop.cpp)
    target_sources(recorder-test PRIVATE tests/registry.cpp)
    target_link_libraries(recorder-test PRIVATE Qt6::Test)
    target_compile_definitions(recorder-test PRIVATE TEST_SHORTCUT_REGISTRY)
    add_test(NAME recorder COMMAND recorder-test shortcuts)
    set_tests_properties(recorder PROPERTIES TIMEOUT 60
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;DBUS_SESSION_BUS_ADDRESS=disabled:")
    if(ENABLE_PLASMA AND TARGET LayerShellQt::Interface)
        target_compile_definitions(desktop-test PRIVATE HAVE_LAYER_SHELL_QT)
        target_link_libraries(desktop-test PRIVATE LayerShellQt::Interface)
    endif()
    add_test(NAME telemetry COMMAND "${CARGO}" test ${CARGO_ARGS} ${RUST_FLAGS})
    add_test(NAME windows COMMAND harness-test)
    set_tests_properties(windows PROPERTIES TIMEOUT 100
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;DBUS_SESSION_BUS_ADDRESS=disabled:")
    add_test(NAME scaled COMMAND harness-test scaleAndOpacity)
    set_tests_properties(scaled PROPERTIES TIMEOUT 30
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;QT_SCALE_FACTOR=1.25;DBUS_SESSION_BUS_ADDRESS=disabled:")
    find_program(VERIFY_PYTHON python3)
    if(VERIFY_PYTHON)
        add_test(NAME launcher COMMAND "${VERIFY_PYTHON}"
            "${CMAKE_CURRENT_SOURCE_DIR}/tests/virtual.py"
            "$<TARGET_FILE_DIR:omaasus-qt>" --bus-only)
        set_tests_properties(launcher PROPERTIES TIMEOUT 410 SKIP_RETURN_CODE 77)
    endif()
endif()
