# PowerShell 7. Android SDK Platform 36, Build Tools 36.0.0 and JDK 17+.
param(
    [string] $Sdk = $env:ANDROID_HOME,
    [string] $BuildTools = (Join-Path $Sdk 'build-tools/36.0.0'),
    [string] $Platform = (Join-Path $Sdk 'platforms/android-36/android.jar'),
    [switch] $Sign,
    [string] $KeyDir = "$env:LOCALAPPDATA/TodoApp/AndroidSigning"
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$tools = (Resolve-Path $BuildTools).Path
$android = (Resolve-Path $Platform).Path
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$work = New-Item -ItemType Directory -Path "$root/target/android/$([guid]::NewGuid())"
$manifest = "$PSScriptRoot/AndroidManifest.xml"
$version = ([xml](Get-Content $manifest -Raw)).manifest.versionName
$name = "TodoApp_${version}_android.apk"

Copy-Item "$PSScriptRoot/res" "$work/res" -Recurse
New-Item -ItemType Directory "$work/res/drawable-nodpi", "$work/classes" | Out-Null
Copy-Item "$root/desktop/src-tauri/icons/icon.png" "$work/res/drawable-nodpi/miku.png"
& "$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
& "$tools/aapt2" link -I $android --manifest $manifest --java "$work/gen" -o "$work/app.apk" "$work/res.zip"
& javac -encoding UTF-8 --release 8 -classpath $android -d "$work/classes" `
    "$work/gen/com/minquankun/todoapp/R.java" "$PSScriptRoot/src/MainActivity.java"
& jar cf "$work/classes.jar" -C "$work/classes" .
& java -cp "$tools/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 26 --lib $android --output $work.FullName "$work/classes.jar"
& jar u0f "$work/app.apk" -C $work.FullName classes.dex
& "$tools/zipalign" -p 4 "$work/app.apk" "$work/aligned.apk"
if (!$Sign) {
    Copy-Item "$work/aligned.apk" "$root/target/android/unsigned.apk"
    Write-Output "Unsigned build in $root/target/android/unsigned.apk"
    return
}

# Use a persistent Windows current-user DPAPI secret. Never create a replacement key during builds.
$secret = Import-Clixml "$KeyDir/password.xml"
try {
    $env:TODOAPP_ANDROID_STORE_PASS = [Net.NetworkCredential]::new('', $secret).Password
    & java -jar "$tools/lib/apksigner.jar" sign --ks "$KeyDir/release.p12" --ks-key-alias todoapp `
        --ks-pass env:TODOAPP_ANDROID_STORE_PASS --v4-signing-enabled false --out "$work/$name" "$work/aligned.apk"
} finally {
    Remove-Item Env:TODOAPP_ANDROID_STORE_PASS -ErrorAction SilentlyContinue
}
& java -jar "$tools/lib/apksigner.jar" verify --verbose --print-certs "$work/$name"
& "$tools/zipalign" -c -p 4 "$work/$name"
Copy-Item "$work/$name" "$root/target/android/$name"
Get-FileHash "$root/target/android/$name" | Format-List
