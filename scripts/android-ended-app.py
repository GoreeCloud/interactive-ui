#!/usr/bin/env python3
"""Check on a real Android system that input survives when the app is ended.

  scripts/android-ended-app.py APK [--serial SERIAL] [--installed]

Installs the example, enters a reason, forbids restarts, sends the app to the
background, ends its process the way Android does when memory is short, and
opens it again. With --installed, it uses the app that is already there and
installs nothing. It touches no other app.
"""
import argparse
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ElementTree

APP = "com.goreecloud.interactiveui.example"
REASON = "Slowtoday"


def adb(*args, check=True):
    command = ["adb", *(["-s", options.serial] if options.serial else []), *args]
    result = subprocess.run(command, capture_output=True, text=True, timeout=120)
    if check and result.returncode:
        sys.exit(f"{' '.join(args[:3])} failed: {result.stdout}{result.stderr}")
    return result.stdout


def screen():
    """What is on the screen: the text and middle of each element of the app."""
    for _ in range(10):
        dump = adb("exec-out", "uiautomator", "dump", "/dev/tty", check=False)
        start, end = dump.find("<?xml"), dump.rfind("</hierarchy>")
        if start >= 0 and end > start:
            found = []
            for node in ElementTree.fromstring(dump[start : end + 12]).iter("node"):
                if node.get("package") != APP:
                    continue
                words = [node.get(k) or "" for k in ("text", "content-desc", "hint")]
                left, top, right, bottom = map(int, re.findall(r"-?\d+", node.get("bounds")))
                place = ((left + right) // 2, (top + bottom) // 2)
                found.append((node.get("class"), " ".join(filter(None, words)), place))
            return found
        time.sleep(1)
    sys.exit("The screen could not be read.")


def wait_for(text, kind=None):
    for _ in range(20):
        for found_kind, words, place in screen():
            if text in words and kind in (None, found_kind):
                return place
        time.sleep(0.5)
    sys.exit(f"“{text}” is not on the screen. It shows: {[w for _, w, _ in screen() if w]}")


def tap(place):
    adb("shell", "input", "tap", *map(str, place))
    time.sleep(0.5)


def launch():
    adb("shell", "am", "start", "-W", "-a", "android.intent.action.MAIN",
        "-c", "android.intent.category.LAUNCHER", "-n", f"{APP}/.MainActivity")


def process():
    return adb("shell", "pidof", APP, check=False).strip()


parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
parser.add_argument("apk", nargs="?")
parser.add_argument("--serial")
parser.add_argument("--installed", action="store_true")
options = parser.parse_args()
if options.installed == bool(options.apk):
    parser.error("give either an APK or --installed")
if options.apk:
    adb("install", "-r", options.apk)
adb("shell", "am", "force-stop", APP)

launch()
tap(wait_for("Service controls"))
tap(wait_for("Forbid restarts"))
wait_for("Allow restarts")
tap(wait_for("Reason", "android.widget.EditText"))
adb("shell", "input", "text", REASON)
wait_for(REASON)
before = process()

adb("shell", "input", "keyevent", "KEYCODE_HOME")
for _ in range(30):
    time.sleep(1)
    # Ends the process only if it is in the background, and keeps its task.
    adb("shell", "am", "kill", APP)
    if not process():
        break
else:
    sys.exit("Android did not end the app.")

launch()
wait_for(REASON)
wait_for("Allow restarts")
after = process()
if not after or after == before:
    sys.exit("The app was not really started again.")
print(f"Android ended process {before}. Process {after} shows the same input and still forbids restarts.")
