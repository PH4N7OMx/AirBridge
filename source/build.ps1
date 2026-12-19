#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$rust = Join-Path $PSScriptRoot 'rust'
# Do not embed the developer's Windows profile/workspace in panic locations.
# Encoded flags keep paths with spaces as a single rustc argument.
$originalEncodedFlags = $env:CARGO_ENCODED_RUSTFLAGS
[string[]]$flags = @()
if ($originalEncodedFlags) { $flags = @($originalEncodedFlags.Split([char]31)) }
elseif ($env:RUSTFLAGS) { $flags = @($env:RUSTFLAGS -split '\s+' | Where-Object { $_ }) }
if ($env:USERPROFILE) { $flags += "--remap-path-prefix=$env:USERPROFILE=/build/home" }
$flags += "--remap-path-prefix=$root=/source/airbridge"
$sdk = Join-Path $rust 'vendor\ffmpeg-airbridge-9.0.2'
if (-not (Test-Path -LiteralPath "$sdk\include\libavcodec\avcodec.h")) { throw 'FFmpeg development package missing. See README.md.' }
Push-Location $rust
try {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }
    Copy-Item -LiteralPath "$sdk\bin\avcodec-63.dll","$sdk\bin\avformat-63.dll","$sdk\bin\avutil-61.dll","$sdk\bin\swscale-10.dll","$sdk\bin\swresample-7.dll" -Destination $root
    Copy-Item -LiteralPath 'target\release\AirBridge.exe' -Destination "$root\AirBridge.exe"
    $runtimeFiles = @('AirBridge.exe','avcodec-63.dll','avformat-63.dll','avutil-61.dll','swscale-10.dll','swresample-7.dll')
    $manifest = foreach ($runtimeFile in $runtimeFiles) {
        $hash = (Get-FileHash -LiteralPath (Join-Path $root $runtimeFile) -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $runtimeFile"
    }
    [IO.File]::WriteAllLines((Join-Path $rust 'build-manifest.sha256'),$manifest)
} finally {
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $originalEncodedFlags
}
