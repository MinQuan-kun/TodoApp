#!/usr/bin/env bash
set -eu
app=com.minquankun.todoapp
capture() {
  adb exec-out screencap -p > "android-$1.png"
  adb shell dumpsys activity activities | grep -E 'ResumedActivity|topResumedActivity' | grep -F "$app"
}
trap 'adb logcat -d -b crash; adb shell svc wifi enable; adb shell svc data enable' EXIT
adb install "$APK"
adb shell svc wifi disable
adb shell svc data disable
sleep 3
adb shell am start -W -n "$app/.MainActivity"
sleep 5
capture offline
adb shell uiautomator dump /sdcard/offline.xml
adb pull /sdcard/offline.xml offline.xml
read -r x y < <(python3 - <<'PY'
import re, xml.etree.ElementTree as ET
button = ET.parse('offline.xml').find(".//node[@resource-id='com.minquankun.todoapp:id/retry']")
left, top, right, bottom = map(int, re.findall('[0-9]+', button.attrib['bounds']))
print((left + right) // 2, (top + bottom) // 2)
PY
)
adb shell svc wifi enable
adb shell svc data enable
sleep 6
adb shell input tap "$x" "$y"
sleep 8
capture online
adb shell uiautomator dump /sdcard/online.xml
adb shell cat /sdcard/online.xml | grep -q 'android.webkit.WebView'
