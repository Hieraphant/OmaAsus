// Runs in the isolated virtual KWin session. Read geometry without moving any window.
workspace.windowAdded.connect(window => {
    function observe() {
        const g = window.frameGeometry;
        print("OmaAsusFrame", window.pid, g.x, g.y, g.width, g.height, window.resourceClass, window.caption);
        if (String(window.resourceClass) === "desktop-test" && g.width === 360 && g.height === 410) {
            callDBus("org.omaasus.TestFrames", "/Frames", "org.omaasus.TestFrames",
                     "Observe", [window.pid, g.x, g.y, g.width, g.height].join(","));
        }
    }
    observe();
    window.frameGeometryChanged.connect(observe);
});
