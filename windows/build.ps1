# Builds math-viz-rust natively on Windows ARM64 with llvm-mingw clang.
# Expects vendored crates under <Root>\vendor and <Root>\.cargo\config.toml.
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File C:\work\math-viz-rust\windows\build.ps1 [-Root C:\work\math-viz-rust] [-Test] [-Shot C:\work\math-viz-rust\build\windows-arm.png]
param(
    [string]$Root = 'C:\work\math-viz-rust',
    [switch]$Test,
    [string]$Shot = 'C:\work\math-viz-rust\build\windows-arm.png'
)

$ErrorActionPreference = 'Continue' # native stderr is not an error; Run checks exit codes

function Step($name) { Write-Host "=== $name ===" }
function Run {
    $cmd = $args[0]
    $rest = @()
    if ($args.Count -gt 1) {
        $rest = $args[1..($args.Count - 1)]
    }
    & $cmd @rest
    if ($LASTEXITCODE -ne 0) {
        throw "$cmd exited $LASTEXITCODE"
    }
}

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$llvmBin  = 'C:\work\tools\llvm\bin'
$cmakeBin = 'C:\work\tools\cmake\bin'
$ninjaBin = 'C:\work\tools\ninja'
$readobj  = "$llvmBin\llvm-readobj.exe"

foreach ($req in @(
    "$cargoBin\cargo.exe",
    "$llvmBin\clang.exe",
    "$llvmBin\llvm-ar.exe",
    $readobj,
    "$cmakeBin\cmake.exe",
    "$ninjaBin\ninja.exe"
)) {
    if (-not (Test-Path $req)) {
        Write-Error "Missing required tool: $req"
        exit 1
    }
}

if (-not (Test-Path $Root)) {
    Write-Error "Source root not found: $Root"
    exit 1
}

$env:PATH = "$cargoBin;$llvmBin;$cmakeBin;$ninjaBin;$env:PATH"
$env:CMAKE_GENERATOR = 'Ninja'
$env:CC = 'clang'
$env:AR = 'llvm-ar'

Set-Location $Root
New-Item -ItemType Directory -Force 'build' | Out-Null

Step 'toolchain'
Run rustc --version
Run cargo --version
Run clang --version
Run cmake --version
Run ninja --version
Write-Host "host arch: $env:PROCESSOR_ARCHITECTURE"
Write-Host "root: $Root"

Step 'building math-viz-rust.exe (release, offline)'
Run cargo build --release --offline --bin math-viz-rust

Step 'artifact'
$exe = 'target\release\math-viz-rust.exe'
if (-not (Test-Path $exe)) {
    Write-Error "Expected binary not found: $exe"
    exit 1
}
Get-Item $exe | Format-Table Name, Length -AutoSize
$headers = & $readobj --file-headers $exe
if ($LASTEXITCODE -ne 0) {
    Write-Error "llvm-readobj failed with exit $LASTEXITCODE"
    exit $LASTEXITCODE
}
$headers | Select-String 'Machine|Subsystem'
if (-not ($headers | Select-String 'IMAGE_FILE_MACHINE_ARM64')) {
    Write-Error "Binary is not IMAGE_FILE_MACHINE_ARM64"
    exit 1
}

if ($Test) {
    Step 'selftest'
    $selftestLog = 'build\selftest.log'
    cmd /c ".\target\release\math-viz-rust.exe --selftest > `"$selftestLog`" 2>&1"
    $testExit = $LASTEXITCODE
    if (Test-Path $selftestLog) {
        Get-Content $selftestLog
    }
    if ($testExit -ne 0) {
        Write-Error "selftest exited $testExit"
        exit $testExit
    }
}

if ($Shot) {
    Step "shot ($Shot)"
    $shotDir = Split-Path -Parent $Shot
    if ($shotDir) {
        New-Item -ItemType Directory -Force $shotDir | Out-Null
    }
    $shotLog = 'build\shot.log'
    cmd /c ".\target\release\math-viz-rust.exe --route function-viewer --theme educational-warm --func sinx --a 1.8 --b 1.4 --h 0.6 --k 0.5 --p 2.8 --size 1280x800 --dpr 2 --shot `"$Shot`" > `"$shotLog`" 2>&1"
    $shotExit = $LASTEXITCODE
    if (Test-Path $shotLog) {
        Get-Content $shotLog
    }
    if ($shotExit -ne 0) {
        Write-Error "shot exited $shotExit"
        exit $shotExit
    }
    if (-not (Test-Path $Shot) -or (Get-Item $Shot).Length -le 0) {
        Write-Error "shot output missing or empty: $Shot"
        exit 1
    }
    Write-Host "shot saved: $Shot ($((Get-Item $Shot).Length) bytes)"
}

Write-Host 'BUILD OK'
