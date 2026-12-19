#!/bin/sh
# Run only under the private session bus created by CTest.
set -eu
app=$1
"$app" --toggle &
first=$!
cleanup() {
    kill "$first" 2>/dev/null || true
    wait "$first" 2>/dev/null || true
}
trap cleanup EXIT
gdbus wait --session --timeout 15 org.omaasus.QtHarness
# Dispatch while the first launch may still be loading QML. Each subsequent
# invocation must return successfully without replacing the original owner.
"$app"
"$app" --toggle
kill -0 "$first"
gdbus call --session --dest org.omaasus.QtHarness --object-path /Launcher \
    --method org.omaasus.QtHarness.ToggleQuick
