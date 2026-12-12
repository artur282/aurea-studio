# Builds the Windows installer with Inno Setup and optionally signs it.
param(
    [string]$Version = "",
    [string]$Target = "x86_64-pc-windows-msvc"
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $root

if (-not $Version) {
    $line = Select-String -Path "Cargo.toml" -Pattern '^version = "([^"]+)"' | Select-Object -First 1
    $Version = $line.Matches[0].Groups[1].Value
}
$Version = $Version.TrimStart("v")
$exe = Join-Path $root "target\release\aurea-studio.exe"
if (-not (Test-Path $exe)) { throw "build first: $exe is missing" }

$iscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) {
    $iscc = (Get-ChildItem "C:\Program Files (x86)\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName)
}
if (-not $iscc) { throw "Inno Setup 6 (ISCC.exe) is not installed" }

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
$icon = Join-Path $root "packaging\aurea-studio.ico"
$voices = Join-Path $root "target\bundled-voices"
& (Join-Path $root "scripts\fetch-voice.ps1") -Destination $voices
& $iscc "/DMyAppVersion=$Version" "/DMyOutputDir=$dist" "/DMySourceExe=$exe" "/DMyIcon=$icon" "/DMyVoicesDir=$voices" "packaging\windows\aurea-studio.iss"
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }

$setup = Join-Path $dist "aurea-studio-$Version-$Target-setup.exe"
if (-not (Test-Path $setup)) { throw "installer not found: $setup" }

$certBase64 = $env:WINDOWS_CERTIFICATE_BASE64
if ($certBase64) {
    $cert = Join-Path $env:RUNNER_TEMP "aurea-studio.pfx"
    [IO.File]::WriteAllBytes($cert, [Convert]::FromBase64String($certBase64))
    $signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if (-not $signtool) {
        $signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" |
            Sort-Object FullName -Descending | Select-Object -First 1
    }
    if (-not $signtool) { throw "signtool.exe not found" }
    & $signtool.FullName sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f $cert /p $env:WINDOWS_CERTIFICATE_PASSWORD $setup
    if ($LASTEXITCODE -ne 0) { throw "signtool failed with exit code $LASTEXITCODE" }
}

Write-Host "==> $setup"
Get-Item $setup | Format-List Name,Length
