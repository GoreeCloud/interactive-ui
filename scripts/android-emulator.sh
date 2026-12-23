#!/usr/bin/env bash
# Start a disposable Android emulator on a GitHub-hosted runner and run a
# command while it is available. Refuses to run anywhere else, so that it
# never disturbs a developer's own devices.
#
#   scripts/android-emulator.sh SYSTEM_IMAGE COMMAND...
set -euo pipefail

if [[ "${RUNNER_ENVIRONMENT:-}" != github-hosted ]]; then
  echo "This script only runs on GitHub-hosted runners." >&2
  exit 1
fi
image=$1
shift
tools="$ANDROID_HOME/cmdline-tools/latest/bin"
adb="$ANDROID_HOME/platform-tools/adb"
export ANDROID_AVD_HOME="$RUNNER_TEMP/avd"
mkdir -p "$ANDROID_AVD_HOME"

[[ -w /dev/kvm ]] || sudo setfacl -m "u:$(id -u):rw" /dev/kvm
(yes || true) | "$tools/sdkmanager" --install emulator platform-tools "$image" > /dev/null
echo no | "$tools/avdmanager" create avd --name test --package "$image" --device pixel_7 --force > /dev/null

# With less memory, Android ends apps during the tests, which looks like a crash.
"$ANDROID_HOME/emulator/emulator" -avd test -memory 6144 -cores 2 -no-window -no-audio -no-boot-anim -no-snapshot \
  -gpu swiftshader_indirect -camera-back none -camera-front none > "$RUNNER_TEMP/emulator.log" 2>&1 &
emulator=$!
finish() {
  local status=$?
  if ((status)); then
    # Tell a failed test from an emulator that stopped.
    kill -0 "$emulator" 2> /dev/null && echo "The emulator is still running." || echo "The emulator has stopped."
    "$adb" devices || true
    free -m
    sudo dmesg | grep -iE "out of memory|killed process|segfault|traps:" | tail -10 || true
    tail -60 "$RUNNER_TEMP/emulator.log"
    echo "Last crashes and low-memory reports on the device:"
    grep -E " F (DEBUG|libc) |AndroidRuntime|lowmemorykiller|am_crash|ANR in|Force stopping|has died" "$RUNNER_TEMP/device.log" | tail -80
    echo "End of the device log:"
    tail -40 "$RUNNER_TEMP/device.log"
  fi >&2
  "$adb" emu kill > /dev/null 2>&1 || kill "$emulator" 2> /dev/null || true
  exit "$status"
}
trap finish EXIT

for _ in $(seq 180); do
  kill -0 "$emulator" 2> /dev/null || exit 1
  [[ "$("$adb" shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" == 1 ]] && break
  sleep 2
done
[[ "$("$adb" shell getprop sys.boot_completed | tr -d '\r')" == 1 ]] || { echo "The emulator did not start." >&2; exit 1; }
for scale in window_animation_scale transition_animation_scale animator_duration_scale; do
  "$adb" shell settings put global "$scale" 0
done
"$adb" logcat -G 16M
"$adb" logcat -v threadtime > "$RUNNER_TEMP/device.log" 2>&1 &
echo "Android $("$adb" shell getprop ro.build.version.release), page size $("$adb" shell getconf PAGE_SIZE)"
"$@"
