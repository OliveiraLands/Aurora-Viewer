#!/usr/bin/env bash
# Smoke test of the Android app on an emulator, run by the Android workflow
# (.github/workflows/android.yml) once the emulator has booted; it also runs
# against any emulator or phone that adb sees:
#
#   bash scripts/android-smoke-test.sh <app.apk> <output folder>
#
# Installs the APK (runtime permissions granted, so the microphone request
# does not hold the first start), starts it, and waits for the renderer to be
# ready. Then it leaves the app running, takes a screenshot, taps the middle
# of the screen (the startup overlay of some versions waits for a tap) and
# takes another. It fails on a crash, a Rust panic, an ANR, a renderer that
# fails or never comes, or an app that is no longer running at the end.
#
# When the viewer reads AURORA_* variables from files/aurora-env.txt, the run
# is the offline demo (AURORA_DEMO=1, no network, no grid); otherwise it is
# the login screen. Nothing ever logs in.
#
# The output folder receives logcat.txt (everything), aurora.txt (the
# viewer's own lines), the screenshots and the device's details.
set -u

apk=$1
out=$2
pkg=org.auroraviewer.aurora
activity=$pkg/.AuroraActivity
# seconds: an arm64 app under the x86_64 image's translation, drawn by the
# software GPU, starts in about a minute on GitHub's runner
ready_timeout=${AURORA_SMOKE_READY_TIMEOUT:-600}
run_after_ready=${AURORA_SMOKE_RUN_SECONDS:-30}

mkdir -p "$out"
fail() {
  echo "::error::$*"
  stop_logcat
  exit 1
}
logcat_pid=
stop_logcat() {
  if [ -n "$logcat_pid" ]; then
    kill "$logcat_pid" 2> /dev/null || true
    wait "$logcat_pid" 2> /dev/null || true
    logcat_pid=
  fi
  grep -a "AuroraViewer" "$out/logcat.txt" > "$out/aurora.txt" 2> /dev/null || true
}

{
  echo "model: $(adb shell getprop ro.product.model)"
  echo "android: $(adb shell getprop ro.build.version.release) (API $(adb shell getprop ro.build.version.sdk))"
  echo "abis: $(adb shell getprop ro.product.cpu.abilist)"
  echo "gles: $(adb shell getprop ro.opengles.version)"
  adb shell wm size
} | tr -d '\r' | tee "$out/device.txt"
if ! grep -q "arm64-v8a" "$out/device.txt"; then
  fail "the emulator runs no arm64-v8a code (the APK's only ABI): use an image with ARM translation (API 30 or later, x86_64)"
fi

adb install -r -g "$apk" || fail "adb install failed"

mode="login screen"
if grep -q "aurora-env.txt" crates/aurora-viewer/src/android.rs 2> /dev/null; then
  # the app's private files folder, reachable because the APK is debuggable
  adb shell "run-as $pkg sh -c 'mkdir -p files && echo AURORA_DEMO=1 > files/aurora-env.txt'" ||
    fail "could not write files/aurora-env.txt"
  mode="offline demo"
fi
echo "mode: $mode" | tee -a "$out/device.txt"

adb logcat -c
adb logcat -v time > "$out/logcat.txt" 2>&1 &
logcat_pid=$!
adb shell am start -W -n "$activity" || fail "the activity did not start"

# the failures that end the run at once, whatever the renderer did
crashed() {
  grep -a -m 5 -E "FATAL EXCEPTION|Fatal signal|panicked at|ANR in $pkg|renderer initialisation failed|OpenGL ES init failed" "$out/logcat.txt"
}

start=$(date +%s)
while :; do
  if hit=$(crashed); then
    echo "$hit"
    fail "the app crashed before its renderer was ready (see logcat.txt)"
  fi
  if ready=$(grep -a -m 1 "renderer ready" "$out/logcat.txt"); then
    echo "after $(( $(date +%s) - start )) s: $ready"
    break
  fi
  if [ $(( $(date +%s) - start )) -ge "$ready_timeout" ]; then
    fail "no \"renderer ready\" line in logcat after $ready_timeout s"
  fi
  sleep 5
done

sleep "$run_after_ready"
adb exec-out screencap -p > "$out/screen-1.png" || true
# the middle of the screen, from "Physical size: 1080x2400"
size=$(adb shell wm size | tr -d '\r' | awk -F'[ x]' '/size/ { w = $(NF - 1); h = $NF } END { print w, h }')
read -r width height <<< "$size"
if [ -n "${width:-}" ] && [ -n "${height:-}" ]; then
  adb shell input tap $((width / 2)) $((height / 2)) || true
fi
sleep 15
adb exec-out screencap -p > "$out/screen-2.png" || true

if hit=$(crashed); then
  echo "$hit"
  fail "the app crashed after its renderer was ready (see logcat.txt)"
fi
if ! adb shell pidof "$pkg" > /dev/null; then
  fail "the app is no longer running (see logcat.txt)"
fi
stop_logcat
echo "OK: $mode, renderer ready, still running $((run_after_ready + 15)) s later"
