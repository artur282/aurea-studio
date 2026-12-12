# Downloads and verifies the bundled default voice (public domain).
param(
    [Parameter(Mandatory = $true)][string]$Destination
)
$ErrorActionPreference = "Stop"
$key = "es_ES-carlfm-x_low"
$base = "https://huggingface.co/rhasspy/piper-voices/resolve/main/es/es_ES/carlfm/x_low"
$target = Join-Path $Destination $key
New-Item -ItemType Directory -Force $target | Out-Null

function Get-VoiceFile {
    param([string]$Name, [long]$Size, [string]$Md5)
    $path = Join-Path $target $Name
    if (Test-Path $path) {
        $item = Get-Item $path
        $hash = (Get-FileHash $path -Algorithm MD5).Hash.ToLowerInvariant()
        if ($item.Length -eq $Size -and $hash -eq $Md5) { return }
    }
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$Name" -OutFile $path
    $item = Get-Item $path
    $hash = (Get-FileHash $path -Algorithm MD5).Hash.ToLowerInvariant()
    if ($item.Length -ne $Size -or $hash -ne $Md5) {
        Remove-Item $path -Force
        throw "checksum mismatch for ${Name}: size=$($item.Length) md5=$hash"
    }
}

Get-VoiceFile "$key.onnx" 28130791 "4137b5aee01ea6241080fc4dbe59a8ee"
Get-VoiceFile "$key.onnx.json" 4159 "f4ab058cc8b5d024f1b123d06049df22"
Get-VoiceFile "MODEL_CARD" 250 "19cb47bbe9e07e8d7937cfd39027d3a9"

Write-Host "voice ready: $target"
Get-ChildItem $target | Format-Table Name, Length
