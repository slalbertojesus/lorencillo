# Tests, then builds the Windows installer and portable .exe into dist\ (never committed).
$ErrorActionPreference = 'Stop'
& "$PSScriptRoot\test.ps1"

$root = Split-Path $PSScriptRoot
Push-Location "$root\app"
try {
    npm run tauri build
    if ($LASTEXITCODE -ne 0) { throw 'build failed' }
} finally { Pop-Location }

$out = "$root\app\src-tauri\target\release"
New-Item -ItemType Directory -Force "$root\dist" | Out-Null
Copy-Item "$out\bundle\nsis\*-setup.exe" "$root\dist\lorencillo-windows-setup.exe"
Copy-Item "$out\lorencillo.exe" "$root\dist\lorencillo-windows-portable.exe"
Get-ChildItem "$root\dist"
