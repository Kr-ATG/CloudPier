param(
    [switch]$SkipRust
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "[1/3] CloudPier release build" -ForegroundColor Cyan

if (-not $SkipRust) {
    # A running build from dist would lock the output file.
    $running = Get-Process CloudPier -ErrorAction SilentlyContinue
    if ($running) {
        Write-Host "      Stopping running CloudPier process..." -ForegroundColor DarkGray
        $running | Stop-Process -Force
        Start-Sleep -Milliseconds 400
    }

    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed with exit code $LASTEXITCODE"
    }
} else {
    Write-Host "      -SkipRust: using existing target\release\CloudPier.exe" -ForegroundColor DarkGray
}

$source = Join-Path $root "target\release\CloudPier.exe"
if (-not (Test-Path $source)) {
    throw "Missing build output: $source. Run without -SkipRust first."
}

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$target = Join-Path $dist "CloudPier.exe"

# A preview instance may have been opened while cargo was compiling; it would
# hold a lock on dist\CloudPier.exe. Close it before replacing the artifact.
for ($attempt = 0; $attempt -lt 4; $attempt++) {
    $running = Get-Process CloudPier -ErrorAction SilentlyContinue
    if ($running) {
        $running | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 500
    }
    try {
        Copy-Item $source $target -Force -ErrorAction Stop
        break
    } catch {
        if ($attempt -eq 3) { throw }
        Start-Sleep -Milliseconds 700
    }
}

$item = Get-Item $target
$sizeMb = [math]::Round($item.Length / 1MB, 2)
$hash = (Get-FileHash $target -Algorithm SHA256).Hash

Write-Host ""
Write-Host "[2/3] Built: $target" -ForegroundColor Green
Write-Host ("      Size: {0} MB ({1:N0} bytes)" -f $sizeMb, $item.Length) -ForegroundColor Green
Write-Host "      SHA256: $hash" -ForegroundColor Green

if ($sizeMb -gt 12.0) {
    Write-Warning "Size budget exceeded: $sizeMb MB > 12 MB."
} else {
    Write-Host "[3/3] Size budget OK (<= 12 MB)" -ForegroundColor Green
}
