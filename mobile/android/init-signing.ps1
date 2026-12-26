# Run once on Windows for a NEW application only. Upgrades require the original key.
param([string] $KeyDir = "$env:LOCALAPPDATA/TodoApp/AndroidSigning")
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows) { throw 'The signing password requires Windows DPAPI.' }
if (Test-Path $KeyDir) { throw 'Signing folder already exists. Restore or reuse the original key.' }
New-Item -ItemType Directory -Path $KeyDir | Out-Null
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
& icacls.exe $KeyDir /inheritance:r /grant:r "*${sid}:(OI)(CI)F" | Out-Null
try {
    $env:TODOAPP_ANDROID_STORE_PASS = [Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
    ConvertTo-SecureString $env:TODOAPP_ANDROID_STORE_PASS -AsPlainText -Force | Export-Clixml "$KeyDir/password.xml"
    & keytool -genkeypair -keystore "$KeyDir/release.p12" -storetype PKCS12 -storepass:env TODOAPP_ANDROID_STORE_PASS `
        -alias todoapp -keyalg RSA -keysize 3072 -validity 12000 -dname 'CN=Miku Todo Android, O=MinQuan-kun'
} finally {
    Remove-Item Env:TODOAPP_ANDROID_STORE_PASS -ErrorAction SilentlyContinue
}
