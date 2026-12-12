# Smoke-tests the Windows installer: silent install, run the CLI, check the
# bundled voice, then uninstall. Intended for a windows-2022 runner.
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $root

$line = Select-String -Path "Cargo.toml" -Pattern '^version = "([^"]+)"' | Select-Object -First 1
$version = $line.Matches[0].Groups[1].Value
$setup = Get-ChildItem "dist\*-setup.exe" | Select-Object -First 1
if (-not $setup) { throw "no installer in dist/" }
$signature = Get-AuthenticodeSignature $setup.FullName
Write-Host "Authenticode: $($signature.Status) $($signature.SignerCertificate.Subject)"

$install = Start-Process -FilePath $setup.FullName -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-" -Wait -PassThru
if ($install.ExitCode -ne 0) { throw "installer failed with exit code $($install.ExitCode)" }

$installDir = Join-Path $env:ProgramFiles "Aurea Studio"
$exe = Join-Path $installDir "aurea-studio.exe"
if (-not (Test-Path $exe)) { throw "installed executable missing: $exe" }
$output = & $exe --version
Write-Host $output
if ($output -notmatch [regex]::Escape($version)) { throw "version mismatch: expected $version, got $output" }

$voice = Join-Path $installDir "voices\es_ES-carlfm-x_low\es_ES-carlfm-x_low.onnx"
if (-not (Test-Path $voice)) { throw "bundled voice missing: $voice" }

$uninstaller = Join-Path $installDir "unins000.exe"
$uninstall = Start-Process -FilePath $uninstaller -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait -PassThru
if ($uninstall.ExitCode -ne 0) { throw "uninstaller failed with exit code $($uninstall.ExitCode)" }
if (Test-Path $exe) { throw "uninstaller left $exe behind" }
Write-Host "Windows installer smoke test passed"
