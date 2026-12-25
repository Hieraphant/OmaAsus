# H009 performance and synchronization recipe

Use the trusted release build from Building-grounds and run QEMU from Testing-Ground.
The test uses simulated telemetry, a fresh guest home and a private D-Bus session.
It never exposes host hardware, network, sockets, storage or credentials to the app.
All application and measurement processes run as the guest's regular user.

## Prepare

First follow [H005 offline desktop setup](../H005/Offline-Desktop.md) in a new
scratch directory through the preparation step, including compilation of the
guest tools. Use the H009 executable for APP. Keep the same directory for all
following commands. Set RECIPE to the absolute path of this Markdown file.
Set VERIFY to the absolute path of Testing-Ground. This converts the disposable
H005 setup for smart placement, variable case names and the longer run.

~~~sh
export RECIPE=/absolute/path/to/Performance-Verification.md
export APP=/absolute/path/to/target/release/omaasus
export VERIFY=/absolute/path/to/Testing-Ground
python3 - "$RECIPE" <<'PY'
from pathlib import Path
import re, sys
files = re.findall(r"^### File ([a-z0-9.]+)\n\n~~~[a-z]*\n(.*?)^~~~$", Path(sys.argv[1]).read_text(), re.S | re.M)
assert len(files) == 8
for name, content in files:
    with Path(name).open("x") as output:
        output.write(content)
def adapt(name, changes):
    p = Path(name)
    s = p.read_text()
    for old, new in changes.items():
        assert s.count(old) == 1, (name, old)
        s = s.replace(old, new)
    p.write_text(s)
adapt('pack.py', {
    "pathlib.Path('guest.cpio')": 'P(os.environ["TEST_CASE"]+".cpio")',
    "'close']": "'close', 'probe']",
    "file('/qa.sh', 'qa.sh')": "file('/qa.sh',os.environ.get('SCRIPT','qa.sh'))",
    'Placement=Centered': 'Placement=Smart',
})
adapt('boot.sh', {
    '-smp 2 -m 1536M': '-smp 3 -m 2560M',
    'timeout -k 2 200': 'timeout -k 2 1350',
    '$VM/guest.cpio': '$VM/${TEST_CASE:-default}.cpio',
})
PY
bash bench measured "$APP"
~~~

Run only the host scripts indicated. Guest entry points require this isolated
image. The script builds a transient initramfs, checks the application hash
before and after, writes `measured.log`, `measured.sha256`, `measured.json`
and three PNGs (`measured.log0.png` through `measured.log2.png`). It then
removes the benchmark initramfs. H005 preparation
also produced a separate guest.cpio in scratch. It is unused by this test.
An optional third argument selects `perf` or `rates` alone. The `trial`
argument requests a 10-second diagnostic at each of 1 and 5 Hz on both
pages.

## What is measured

* Three TCG vCPUs, 2560 MiB RAM, KWin Wayland with QPainter and an Xvfb target
  of 1800 × 1080. The application runs natively on Wayland using Iced tiny-skia.
  KWin places the 1100 × 700 and 460 × 510 client areas side by side at
  (0,35) and (1100,35). The driver checks dashboard visibility by pixels,
  controls the windows through the tray and confirms the app D-Bus PID.
* At 2 Hz, time five process launches from just before exec to the first
  composited Main Dashboard pixels. The first includes guest cold caches.
  Polling starts immediately, with a 10 ms sleep between reads. The final
  polling interval accompanies each time in milliseconds.
* On launch five, settle each state for three seconds and measure one process
  in order Main, both, hidden, Quick. Each period lasts 60 guest-monotonic
  seconds, using absolute deadlines. Each of 60 one-second intervals records
  user plus system ticks from stat and Pss from smaps_rollup. One vCPU fully
  occupied is 100%. Mean CPU uses total ticks over total elapsed time.
  Peak CPU is the largest interval rate. PSS is in MiB and peaks are sampled.
  The screenshot follows the both-visible period. These runs have no markers.
* In fresh processes, enable markers at 1, 2 and 5 Hz. At each rate,
  observe both Dashboards for 60 seconds and both Processor views for 60
  seconds. The guest checks selected tabs by pixel color on both windows
  before and after each run. A PROCESSOR record with zeros before
  switching tabs means the driver has to click the Processor tabs.
  Both values must be 1 at measurement time. PAGE identifies the observed client views. The
  two final screenshots follow the 5 Hz observations. XGetImage reads both
  markers from the nested compositor in each poll. Each 192 × 4 pixel marker
  carries 0xD5, the low 16 bits of the sample sequence, then 24 low bits of
  guest epoch milliseconds when sampled. The values are LSB first. Subtract
  that time from the guest real-time clock at detection for displayed latency.
  For each shared ID, compare the first detections using the guest monotonic
  clock for absolute skew. Exclude initial pre-existing samples and the
  trailing part beyond the last ID reached by both windows. Report skipped
  IDs separately. Count how often the observer first detected a shared ID
  on Main, Quick or both in the same scan. "Same scan" means simultaneous
  at the available polling resolution. A skipped ID means the observer never saw it on screen.
  Frame coalescing or a polling gap can both produce such a result. P95 uses
  nearest rank. Marker detection measures compositor output, subject to poll
  intervals. These numbers do not predict performance on a physical FA617NT.
* In the serial log, FRAME gives startup and last poll intervals in ms.
  SAMPLE gives PID, state, duration and ticks/second. USAGE gives state,
  interval, elapsed seconds, tick delta and PSS in KiB. SCAN gives rate,
  elapsed ms, number of observations, invalid reads and largest poll gap in ms.
  OBS gives rate, elapsed ms, preceding poll gap in ms, Main ID, Main age in ms,
  Quick ID and Quick age in ms whenever a marker changes.

## Additional scratch files

### File bench

~~~sh
#!/bin/bash
# Dependencies and launch script variables are described in the H009 recipe.
set -euo pipefail
cd "$(dirname "$0")"
case_name=${1:?pass a unique report name}
case "$case_name" in start|boot|qa) exit 1;; esac
bin=$(realpath "${2:?pass the absolute path to the approved release executable}")
kind=${3:-all}
case "$kind" in trial|all|perf|rates) :;;*) exit 1;;esac
case "$case_name" in *[![:alnum:]._-]*|.*|-*) echo 'Invalid report name' >&2; exit 1;; esac
export TMPDIR=$PWD
gcc -Wall -Wextra -Werror -O2 probe.c -o probe -l:libX11.so.6
sha256sum "$bin" | tee "$case_name.sha256"
{
    cat start.sh
    if [ "$kind" = perf ] || [ "$kind" = all ]; then
        echo 'echo SECTION perf;LAUNCHES=5;DURATION=60'
        cat perf
    fi
    if [ "$kind" = rates ] || [ "$kind" = all ] || [ "$kind" = trial ]; then
        echo 'echo SECTION sync; RATES="1 2 5"'
        if [ "$kind" = trial ]; then
            echo 'RATES="1 5"; SECONDS_PER_RATE=10'
        else
            echo 'SECONDS_PER_RATE=60'
        fi
        cat sync
    fi
} >"$case_name.sh"
bash run "$case_name" "$case_name.sh" "$bin"
sha256sum -c "$case_name.sha256"
options=()
if [ "$kind" = trial ]; then options+=(--trial); fi
python3 decode2.py "$case_name.log"
python3 analyse.py "$case_name.log" "${options[@]}" | tee "$case_name.json"
~~~

### File run

~~~sh
#!/bin/bash
set -eu
cd "$(dirname "$0")"
export TEST_CASE=$1 SCRIPT=$2
: "${VERIFY:?Pass the absolute path of Testing-Ground in VERIFY}"
python3 pack.py "$3" kwin
trap 'rm -f -- "$TEST_CASE.cpio"' EXIT
bash boot.sh "$VERIFY" >"$TEST_CASE.log" 2>&1
grep -E 'FRAME|SAMPLE|SCAN|probe:|COMPLETED|Exit OK' "$TEST_CASE.log" | cut -c1-125
~~~

### File start.sh

~~~sh
#!/bin/sh
# Guest driver. Xvfb is the capture target for nested KWin, never a host display.
set -eu
[ "$(id -u)" -eq 1000 ]
echo "H009 BEGIN"
echo "Virtual CPUs $(grep -c ^processor /proc/cpuinfo)"
grep '^MemTotal' /proc/meminfo
[ "$(grep -c ^processor /proc/cpuinfo)" = 3 ]
id
export DISPLAY=:42 QT_QPA_PLATFORM=xcb KWIN_COMPOSE=Q QT_QUICK_BACKEND=software
export XKB_DEFAULT_LAYOUT=us XDG_CURRENT_DESKTOP=KDE LC_ALL=C.UTF-8 LANG=C.UTF-8
export QT_PLUGIN_PATH=/usr/lib/x86_64-linux-gnu/qt6/plugins XCURSOR_THEME=default
export RUST_BACKTRACE=1 RUST_LOG=warn

wait_for() {
    count=0
    until [ -e "$1" ]; do
        if [ "$count" -ge 80 ]; then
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
launch() {
    /probe state 0
    : >/tmp/tray
    : >/tmp/start
    /probe start >/tmp/app.log 2>&1 &
    pid=$!
    /probe frame || { tail /tmp/app.log; exit 2; }
    sleep .5
    tray=$(head -1 /tmp/tray)
    [ -n "$tray" ]
    [ "$(owner)" = "(uint32 $pid,)" ]
    /probe state 1
}
quit() {
    menu >/dev/null
    select_menu "Quit OmaAsus"
    wait "$pid"
    tail -3 /tmp/app.log
    sleep 1
    /probe state 0
}
~~~

### File perf

~~~sh
export OMAASUS_QA_HZ=2
i=1
while [ "$i" -lt "$LAUNCHES" ]; do
    launch
    quit
    i=$((i+1))
done
launch
measure() {
    sleep 3
    /probe state "$2"
    /probe sample "$pid" "$1" "$DURATION"
    /probe state "$2"
}
measure main 1
item Activate
measure both 3
/snap
item Activate
sleep 2
/probe state 1
/snap key
measure hidden 0
item Activate
measure quick 2
quit
echo "Exit OK"
~~~

### File sync

~~~sh
export OMAASUS_QA=1
for hz in $RATES; do
    export OMAASUS_QA_HZ="$hz"
    launch
    item Activate
    sleep 4
    echo PAGE dashboard
    /probe state 3
    /probe sync "$hz" "$SECONDS_PER_RATE"
    /probe state 3
    if [ "$hz" = 5 ]; then /snap; fi
    # Switching focus while KWin repaints can consume a click.
    echo PAGE processor
    attempts=0
    until /probe processor; do
        attempts=$((attempts+1))
        [ "$attempts" -le 3 ]
        /snap click 280 115
        sleep 2
        /snap click 1330 104
        sleep 2
    done
    sleep 2
    /probe processor
    /probe sync "$hz" "$SECONDS_PER_RATE"
    /probe processor
    if [ "$hz" = 5 ]; then /snap; fi
    quit
done
echo "Exit OK"
~~~

### File probe.c

~~~c
// Guest-only observer for KWin/Xvfb at :42. No links to the app process.
#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <time.h>
#include <unistd.h>

typedef void Display;
typedef unsigned long Window;
extern Display *XOpenDisplay(char *);
extern Window XDefaultRootWindow(Display *);
extern void *XGetImage(Display *, Window, int, int, unsigned int, unsigned int, unsigned long, int);
extern unsigned long XGetPixel(void *, int, int);
extern int XDestroyImage(void *);
extern int XDisplayWidth(Display *,int);
extern int XDisplayHeight(Display *,int);
static Display *d;
static Window root;

static void check(int ok,const char *name) {
    if(!ok){fprintf(stderr,"probe: %s\n",name);exit(2);}
}
static long long ns(clockid_t clk) {
    struct timespec ts;
    check(!clock_gettime(clk,&ts),"clock");
    return (long long)ts.tv_sec*1000000000+ts.tv_nsec;
}
static void until(long long t) {
    struct timespec ts={t/1000000000,t%1000000000};
    int r;
    do r=clock_nanosleep(CLOCK_MONOTONIC,TIMER_ABSTIME,&ts,NULL);while(r==EINTR);
    check(r==0,"sleep");
}
static void *strip(int y,int n) {
    void *im=XGetImage(d,root,0,y,n,1,~0UL,2);
    check(im!=NULL,"XGetImage");
    return im;
}
static int mint(void *im,int x) {
    unsigned long pix=XGetPixel(im,x,0);
    unsigned long r=pix>>16&255,g=pix>>8&255,b=pix&255;
    return r>=95&&r<150&&g>=175&&b>=140&&b<=200;
}
static int visible(void) {
    void *im=strip(108,1292);
    int state=0;
    if(mint(im,44)&&mint(im,168)) state|=1;
    if(mint(im,1144)&&mint(im,1210)) state|=2;
    if(mint(im,44)&&mint(im,110)&&!mint(im,168)) state|=2;
    XDestroyImage(im);
    return state;
}
static void frame(void) {
    long long start=0,prev=0;
    for(int n=0;n<500&&!start;n++) {
        FILE *f=fopen("/tmp/start","r");
        if(f){if(fscanf(f,"%lld",&start)!=1)start=0;fclose(f);}
        if(!start)usleep(5000);
    }
    check(start>0,"start timestamp");
    prev=start;
    for(;;) {
        int state=visible();
        long long now=ns(CLOCK_MONOTONIC);
        if(state&1) {
            printf("FRAME %.3f %.3f\n",(now-start)/1e6,(now-prev)/1e6);
            return;
        }
        check(now-start<40000000000LL,"first dashboard");
        prev=now;
        usleep(10000);
    }
}
// Read simultaneous display labels from a single scan line, 48 four-pixel cells each.
static uint64_t mark(void *im,int x) {
    uint64_t bits=0;
    for(unsigned i=0;i<48;i++) {
        int v=XGetPixel(im,x+2+4*i,0)&255;
        if(v>223)bits|=1ULL<<i;
        else if(v>31)return 0;
    }
    return (bits&255)==0xd5?bits>>8:0;
}
struct obs {long long epoch,mono,gap; uint64_t m,q;};
static void sync_qa(int hz,int seconds) {
    struct obs all[2048];
    int total=0,n=0,invalid=0;
    long long t0=ns(CLOCK_MONOTONIC),prev=t0,gapmax=0;
    while(prev-t0<1000000000LL*seconds) {
        void *im=strip(37,1292);
        long long epoch=ns(CLOCK_REALTIME),mono=ns(CLOCK_MONOTONIC);
        uint64_t m=mark(im,0), q=mark(im,1100);
        XDestroyImage(im);
        if(mono-prev>gapmax)gapmax=mono-prev;
        if(!m||!q)invalid++;
        else if(n==0||m!=all[n-1].m||q!=all[n-1].q){
            check(n<2048,"observation buffer");
            all[n++]=(struct obs){epoch,mono,mono-prev,m,q};
        }
        prev=mono;
        total++;
        usleep(10000);
    }
    printf("SCAN %d %.3f %d %d %.3f\n",hz,(prev-t0)/1e6,total,invalid,gapmax/1e6);
    for(int i=0;i<n;i++){
        struct obs o=all[i];
        unsigned now=(o.epoch/1000000)&0xffffff;
        printf("OBS %d %.3f %.3f %u %u %u %u\n",hz,(o.mono-t0)/1e6,o.gap/1e6,
          (unsigned)(o.m&65535),(now-(unsigned)(o.m>>16))&0xffffff,
          (unsigned)(o.q&65535),(now-(unsigned)(o.q>>16))&0xffffff);
    }
    check(invalid==0&&n>1,"missing markers");
}
static long cpu(int pid) {
    char path[80],line[2048];
    snprintf(path,sizeof path,"/proc/%d/stat",pid);
    FILE *f=fopen(path,"r");
    check(f&&fgets(line,sizeof line,f),"stat");
    fclose(f);
    char *p=strrchr(line,')');
    check(p!=NULL,"stat comm");
    char *s=strtok(p+1," ");
    for(int i=3;i<14&&s;i++)s=strtok(NULL," ");
    check(s!=NULL,"utime");
    long ticks=atol(s);
    s=strtok(NULL," ");
    check(s!=NULL,"stime");
    return ticks+atol(s);
}
static long pss(int pid) {
    char path[80],line[256];
    snprintf(path,sizeof path,"/proc/%d/smaps_rollup",pid);
    FILE *f=fopen(path,"r");
    check(f!=NULL,"smaps_rollup");
    long kb=0;
    while(fgets(line,sizeof line,f))if(sscanf(line,"Pss: %ld kB",&kb)==1)break;
    fclose(f);
    check(kb>0,"PSS");
    return kb;
}
static void sample(int pid,const char *state,int duration) {
    long long t[61];
    long ticks[61],kb[61];
    check(duration>0&&duration<=60,"duration");
    printf("SAMPLE %d %s %d %ld\n",pid,state,duration,sysconf(_SC_CLK_TCK));
    fflush(stdout);
    for(int i=0;i<=duration;i++){
        if(i)until(t[0]+1000000000LL*i);
        ticks[i]=cpu(pid);
        t[i]=ns(CLOCK_MONOTONIC);
        if(i)kb[i]=pss(pid);
    }
    for(int i=1;i<=duration;i++)
        printf("USAGE %s %d %.6f %ld %ld\n",state,i,(t[i]-t[i-1])/1e9,ticks[i]-ticks[i-1],kb[i]);
}
int main(int argc,char **argv) {
    check(getuid()==1000&&getenv("DISPLAY")&&!strcmp(getenv("DISPLAY"),":42"),"guest environment");
    if(argc==2&&!strcmp(argv[1],"start")){
        unsetenv("DISPLAY");
        FILE *f=fopen("/tmp/start","w");
        check(f!=NULL,"create timestamp");
        fprintf(f,"%lld\n",ns(CLOCK_MONOTONIC));
        fclose(f);
        execlp("omaasus","omaasus","--simulate",(char *)NULL);
        check(0,"exec");
    }
    if(argc==5&&!strcmp(argv[1],"sample")){
        sample(atoi(argv[2]),argv[3],atoi(argv[4]));return 0;
    }
    d=XOpenDisplay(":42");
    check(d&&XDisplayWidth(d,0)==1800&&XDisplayHeight(d,0)==1080,"Xvfb");
    root=XDefaultRootWindow(d);
    if(argc==2&&!strcmp(argv[1],"frame"))frame();
    else if(argc==2&&!strcmp(argv[1],"processor")){
        void *im=strip(108,1401);
        int main=mint(im,222)&&mint(im,340)&&!mint(im,44);
        int quick=mint(im,1280)&&mint(im,1370)&&!mint(im,1144);
        XDestroyImage(im);
        printf("PROCESSOR %d %d\n",main,quick);
        return main&&quick?0:1;
    }
    else if(argc==3&&!strcmp(argv[1],"state")){
        int actual=visible();
        printf("STATE expected %d actual %d\n",atoi(argv[2]),actual);
        check(atoi(argv[2])==actual,"visibility");
    }
    else if(argc==4&&!strcmp(argv[1],"sync"))sync_qa(atoi(argv[2]),atoi(argv[3]));
    else return 1;
    return 0;
}
~~~

### File analyse.py

~~~python
#!/usr/bin/env python3
"""Summarize the guest-side logs. No use of host timestamps or profiler estimates."""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean, median

def stats(items):
    values = sorted(items)
    if not values:
        return {}
    return dict(n=len(values), mean=round(fmean(values),3), median=round(median(values),3),
                p95=round(values[math.ceil(.95*len(values))-1],3), maximum=round(values[-1],3))

def sync(scan, rows):
    length, count, invalid, longest_gap = scan
    assert invalid==0 and len(rows)>1
    first = [dict(),dict()]
    overlap = []
    for time,gap,m,ma,q,qa in rows:
        if m==q:
            overlap.append(abs(ma-qa))
        for surface,seq,age in [(0,m,ma),(1,q,qa)]:
            existing=first[surface]
            assert not existing or seq>=max(existing), 'sample ID regression'
            existing.setdefault(seq,(time,age))
    # Compare a common *interior* sequence span so neither stream's previous
    # sample at scan start, nor an in-flight final sample, counts as a miss.
    a,b=first
    lo=max(min(a),min(b))+1
    hi=min(max(a),max(b))
    expected=set(range(lo,hi+1))
    pairs=sorted(set(a)&set(b)&expected)
    assert hi>=lo
    def summary(series):
        shown=sorted(expected&set(series))
        return dict(first_ms=stats([series[k][1] for k in shown]),
                    observed=len(shown),unobserved=len(expected)-len(shown))
    deltas=[b[p][0]-a[p][0] for p in pairs]
    stamps=[abs(a[p][0]-a[p][1]-b[p][0]+b[p][1]) for p in pairs]
    max_divergence=max(abs(m-q) for _,_,m,ma,q,qa in rows)
    skew=sum((nxt[0]-row[0]) for row,nxt in zip(rows,rows[1:]+[(length,)]) if row[2]!=row[4])
    return dict(ms=length,scans=count,mean_interval_ms=round(length/count,3),
                longest_gap_ms=longest_gap,invalid=invalid,first=lo,last=hi,expected=len(expected),
                main=summary(a),quick=summary(b),abs_skew_ms=stats([abs(x) for x in deltas]),
                quick_first=sum(x<0 for x in deltas),main_first=sum(x>0 for x in deltas),
                simultaneous=sum(x==0 for x in deltas),
                main_only=len(expected&(set(a)-set(b))),quick_only=len(expected&(set(b)-set(a))),
                neither=len(expected-set(a)-set(b)),max_sample_gap=max_divergence,
                differing_id_percent=round(100*skew/length,2),
                paired_clock_residual_ms=stats(stamps),same_scan_stamp_gap_ms=stats(overlap))

def read(paths,strict):
    start=[]; states={}; scans={}; obs={}; bench_pid=set();mode=''
    page=None
    check=None
    for path in paths:
        lines=path.read_text(errors='replace').splitlines()
        if strict:
            assert 'Virtual CPUs 3' in lines
            assert 'Desktop UID 1000 GID 1000' in lines
            assert 'H005 VM SESSION COMPLETED 0' in lines
            assert 'WAYLAND session' in lines and 'Exit OK' in lines
            assert not any('probe:' in ln for ln in lines)
        for ln in lines:
            fields=ln.split()
            if not fields: continue
            kind,*v=fields
            if kind=='SECTION':
                mode=v[0]
            if kind=='PAGE':
                check=None
                page=v[0]
                assert page in ('dashboard','processor')
            if kind=='STATE':
                assert v[1]==v[3]
                check='dashboard' if v[3]=='3' else None
            if kind=='PROCESSOR':
                check='processor' if v==['1','1'] else None
            if kind=='FRAME' and mode!='sync':
                start.append([float(t) for t in v])
            if kind=='SAMPLE':
                pid,label,duration,clk=v
                bench_pid.add(pid)
                assert label not in states
                states[label]=(int(clk),int(duration),[])
            if kind=='USAGE':
                label,i,dt,cpu,pss=v
                series=states[label][2]
                assert len(series)+1==int(i) and float(dt)>0 and int(pss)>0
                series.append((float(dt),int(cpu),int(pss)))
            if kind=='SCAN':
                hz,ms,count,invalid,longest=v
                assert page and check==page and (page,int(hz)) not in scans
                scans[page,int(hz)]=(float(ms),int(count),int(invalid),float(longest))
                obs[page,int(hz)]=[]
            if kind=='OBS':
                hz,time,gap,*markers=v
                obs[page,int(hz)].append((float(time),float(gap),*map(int,markers)))
    out={}
    if start:
        if strict: assert len(start)==5
        out['launch_ms']=dict(samples=[t for t,_ in start],median=median(t for t,_ in start),
                              polling_intervals=[g for _,g in start])
    if states:
        if strict:
            assert set(states)=={'main','quick','both','hidden'} and len(bench_pid)==1
        results={}
        for state,(clk,n,samples) in states.items():
            assert len(samples)==n
            seconds=sum(s[0] for s in samples)
            if strict: assert n==60 and abs(seconds-60)<0.5
            cpu=[ticks*100/(clk*dt) for dt,ticks,_ in samples]
            pss=[kb/1024 for _,_,kb in samples]
            results[state]=dict(count=n,seconds=round(seconds,4),hz=clk,
                    cpu_mean=round(sum(s[1] for s in samples)*100/(clk*seconds),3),
                    cpu_peak=round(max(cpu),3), pss_mean_MiB=round(fmean(pss),3),
                    pss_peak_MiB=round(max(pss),3))
        out['performance']=results
    if scans:
        if strict:
            assert set(scans)=={(p,h) for p in ['dashboard','processor'] for h in [1,2,5]}
            assert all(scan[0]>=60000 for scan in scans.values())
        out['sync']={f'{p} {hz}':sync(scan,obs[p,hz]) for (p,hz),scan in sorted(scans.items())}
    return out

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('logs',type=Path,nargs='+')
    p.add_argument('--trial',action='store_true',help='Allow shortened runs')
    args=p.parse_args()
    print(json.dumps(read(args.logs,not args.trial),indent=2))
~~~

### File decode2.py

~~~python
import re,zlib,base64,sys
from pathlib import Path
from PIL import Image
s=Path(sys.argv[1]).read_text(errors="replace")
for i,block in enumerate(re.findall(r"IMAGE 1800 1080 7200 \d+\n([A-Za-z0-9+/=\n]+)ENDIMAGE",s)):
 im=Image.frombytes('RGB',(1800,1080),zlib.decompress(base64.b64decode(block)),'raw','BGRX',7200)
 im.save(sys.argv[1]+str(i)+'.png')
 print(i,im.getbbox())
~~~
