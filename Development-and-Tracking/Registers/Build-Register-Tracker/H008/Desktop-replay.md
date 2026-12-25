# H008 · Replay the execution checks

Use the [performance setup](Performance-Verification.md) in disposable scratch through its benchmark run. This replay uses a separate guest with no attached host directories. Run the following commands from that same scratch directory. The synthetic configuration belongs exclusively to the new guest. The two event flags here are explicitly enabled to verify startup. They default off with a new file.

~~~sh
cat > case.tsv <<'TSV'
FA617NT	1
app	2	1	1	3
quick	2	460	1040	16	97	SHORTCUT_PLACEHOLDER
profile	Power saver	0
profile	Balanced	2
set	CPU · Core boost	Off
set	Keyboard · Brightness	Low
profile	Performance	4
set	Cooling · CPU fan	Auto
set	CPU · Core boost	On
set	RX 7700S (0000:03:00.0) · Power cap (W)	110
set	RyzenAdj · PROCHOT recovery (raw)	5
events	1	1
TSV
python3 - <<'PY'
from pathlib import Path
case=Path("case.tsv")
case.write_text(case.read_text().replace('SHORTCUT_PLACEHOLDER',''))
p=Path('pack.py')
s=p.read_text()
marker="data('TRAILER!!!'"
assert s.count(marker)==1
insertion='''dir("home/qa/.config/omaasus",0o700,1000)
dir("home/qa/.config/omaasus/simulation",0o700,1000)
data("home/qa/.config/omaasus/simulation/fa617nt-v1.tsv", P("case.tsv").read_bytes(),uid=1000)
'''
Path('pack-execution.py').write_text(s.replace(marker,insertion+marker))
PY
cat > execution.sh <<'GUEST'
#!/bin/sh
# Guest driver. Xvfb is the capture target for nested KWin, never a host display.
set -eu
[ "$(id -u)" -eq 1000 ]
echo "H008 BEGIN"
id
export DISPLAY=:42 QT_QPA_PLATFORM=xcb KWIN_COMPOSE=Q QT_QUICK_BACKEND=software
export XKB_DEFAULT_LAYOUT=us XDG_CURRENT_DESKTOP=KDE LC_ALL=C.UTF-8 LANG=C.UTF-8
export QT_PLUGIN_PATH=/usr/lib/x86_64-linux-gnu/qt6/plugins XCURSOR_THEME=default
export RUST_BACKTRACE=1 RUST_LOG=warn

wait_for() {
    count=0
    until [ -e "$1" ]; do
        if [ "$count" -ge 25 ]; then
            echo "Timeout waiting for $1"
            tail -15 "$2"
            exit 2
        fi
        sleep .5
        count=$((count+1))
    done
}

Xvfb :42 -screen 0 1800x1080x24 -nolisten tcp -noreset -extension GLX >/tmp/x.log 2>&1 &
wait_for /tmp/.X11-unix/X42 /tmp/x.log
xwininfo -root | head
/watch &
if [ -x /usr/bin/kwin_wayland ]; then
    export XDG_SESSION_TYPE=wayland
    kwin_wayland --x11-display :42 --no-lockscreen --width 1800 --height 1080 \
        --socket qa-wayland >/tmp/kwin.log 2>&1 &
    wait_for "$XDG_RUNTIME_DIR/qa-wayland" /tmp/kwin.log
    tail -10 /tmp/kwin.log
    export WAYLAND_DISPLAY=qa-wayland WINIT_UNIX_BACKEND=wayland
    echo "WAYLAND session"
else
    export WINIT_UNIX_BACKEND=x11 XDG_SESSION_TYPE=x11
    echo "X11 session"
fi

call() {
    dest=$1 path=$2 method=$3
    shift 3
    gdbus call --session --dest "$dest" --object-path "$path" --method "$method" "$@"
}
owner() {
    call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus.GetConnectionUnixProcessID io.github.Hieraphant.OmaAsus
}
item() {
    call "$tray" /StatusNotifierItem "org.kde.StatusNotifierItem.$1" 0 0
}
menu() {
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label']" | tee /tmp/menu
}
select_menu() {
    entry=$(sed -n "s/.*(\\([0-9][0-9]*\\), {['\"]label['\"]: <['\"]$1['\"]>}.*/\\1/p" /tmp/menu)
    [ -n "$entry" ]
    echo "Menu $entry $1"
    call "$tray" /MenuBar com.canonical.dbusmenu.Event "$entry" clicked "<0>" 0
}

[ "$XDG_SESSION_TYPE" = wayland ]
(unset DISPLAY;export WAYLAND_DEBUG=client;exec omaasus --simulate) >/tmp/app.log 2>&1 &
pid=$!
wait_for /tmp/tray /tmp/app.log
tray=$(head -1 /tmp/tray)
sleep 5
[ "$(owner)" = "(uint32 $pid,)" ]
take(){
    sleep 3
    kill -0 "$pid"
    echo "Capture $1"
    grep -E 'set_title' /tmp/app.log|tail -2
    /snap
}
click(){
    /snap click "$1" "$2"
    sleep 2
}
item Activate
sleep 4
click 1000 115
take settings
click 672 491
click 1340 238
take fail
click 100 115
take result
click 1494 278
take retry
click 1260 239
click 820 115
click 820 330
take preview
click 88 473
take pending
click 90 452
take restart
# Match each tab in Quick to its Main counterpart.
click 1330 141
take asus
click 280 115
click 1330 104
take processor
click 466 115
click 1481 104
take graphics
click 630 115
click 1180 141
take cooling
click 1003 115
click 1481 141
take preferences
click 104 115
click 1180 104
take final
menu
select_menu "Quit OmaAsus"
wait "$pid"
cat /home/qa/.config/omaasus/simulation/fa617nt-v1.tsv
echo "Exit OK"
GUEST
export TEST_CASE=execution SCRIPT=execution.sh
python3 pack-execution.py "$APP" kwin
bash boot.sh "$VERIFY" > execution.log 2>&1
grep -E '^Capture |^Exit OK|^H005 VM SESSION COMPLETED' execution.log
python3 decode2.py execution.log
~~~

The driver runs only inside the guest. Check the 13 results against [the screen sequence](Screenshots.md). The boot tool retains its H005 session label. The recorded result is a zero status. The click coordinates assume the documented placement, fonts, content and default scaling. Recheck positions if any of those change. Keep this run separate from the benchmark so that serial screenshot transfer does not affect the timed observations.
