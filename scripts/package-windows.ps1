# Stages the Windows x86_64 release archive with bundled sherpa-onnx DLLs.
# Usage: scripts/package-windows.ps1 [SHERPA_ONNX_LIB_DIR]
param(
    [Parameter(Position = 0)]
    [string]$SherpaLibDir = $env:SHERPA_ONNX_LIB_DIR
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Root = Split-Path -Parent $PSScriptRoot
$Dist = Join-Path $Root "dist"
$StageName = "murlyka-x86_64-pc-windows-msvc"
$Stage = Join-Path $Dist $StageName
$Zip = Join-Path $Dist "$StageName.zip"
$Binary = Join-Path (Join-Path (Join-Path $Root "target") "release") "murlyka.exe"

function Fail {
    param([string]$Message)
    [Console]::Error.WriteLine("package-windows: $Message")
    exit 1
}

if ([string]::IsNullOrWhiteSpace($SherpaLibDir)) {
    Fail "set SHERPA_ONNX_LIB_DIR or pass the sherpa lib directory as the first argument"
}
if (-not (Test-Path -LiteralPath $SherpaLibDir -PathType Container)) {
    Fail "sherpa lib directory not found: $SherpaLibDir"
}
$RequiredLibs = @("sherpa-onnx-c-api.dll", "onnxruntime.dll")
foreach ($lib in $RequiredLibs) {
    $path = Join-Path $SherpaLibDir $lib
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        Fail "missing $path"
    }
}
if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) {
    Fail "missing $Binary; build it first with: cargo build --release --locked --features sherpa"
}
$Docs = @("LICENSE", "THIRD_PARTY.md", "README.md")
foreach ($doc in $Docs) {
    $path = Join-Path $Root $doc
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        Fail "missing $path"
    }
}
$Licenses = Join-Path $Root "LICENSES"
if (-not (Test-Path -LiteralPath $Licenses -PathType Container)) {
    Fail "missing $Licenses"
}

$CargoToml = Join-Path $Root "Cargo.toml"
if (-not (Test-Path -LiteralPath $CargoToml -PathType Leaf)) {
    Fail "missing $CargoToml"
}
$CargoText = Get-Content -LiteralPath $CargoToml -Raw
$VersionSection = [regex]::Match($CargoText, '(?ms)^\[workspace\.package\]\s*\r?\n(.*?)(?=^\[|\z)')
if (-not $VersionSection.Success) {
    Fail "cannot find [workspace.package] in $CargoToml"
}
$VersionMatch = [regex]::Match($VersionSection.Groups[1].Value, '(?m)^\s*version\s*=\s*"([^"]+)"')
if (-not $VersionMatch.Success) {
    Fail "cannot determine workspace version from $CargoToml"
}
$ExpectedVersion = "murlyka $($VersionMatch.Groups[1].Value)"
$RequiredFiles = @("murlyka.exe", "sherpa-onnx-c-api.dll", "onnxruntime.dll", "LICENSE", "THIRD_PARTY.md", "README.md")

if (Test-Path -LiteralPath $Stage) {
    Remove-Item -LiteralPath $Stage -Recurse -Force
}
New-Item -ItemType Directory -Path $Stage -Force | Out-Null

Copy-Item -LiteralPath $Binary -Destination (Join-Path $Stage "murlyka.exe")
foreach ($lib in $RequiredLibs) {
    Copy-Item -LiteralPath (Join-Path $SherpaLibDir $lib) -Destination (Join-Path $Stage $lib)
}
foreach ($doc in $Docs) {
    Copy-Item -LiteralPath (Join-Path $Root $doc) -Destination (Join-Path $Stage $doc)
}
Copy-Item -LiteralPath $Licenses -Destination (Join-Path $Stage "LICENSES") -Recurse

function Assert-PackageFiles {
    param([string]$Directory)
    foreach ($required in $RequiredFiles) {
        $path = Join-Path $Directory $required
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            Fail "package file missing: $path"
        }
    }
    $licensesDir = Join-Path $Directory "LICENSES"
    if (-not (Test-Path -LiteralPath $licensesDir -PathType Container)) {
        Fail "package file missing: $licensesDir"
    }
}

function Assert-PackageVersion {
    param([string]$Directory)
    $exe = Join-Path $Directory "murlyka.exe"
    $versionOutput = & $exe --version
    if ($LASTEXITCODE -ne 0) {
        Fail "$exe failed to run (exit code $LASTEXITCODE)"
    }
    $versionText = ($versionOutput | Out-String).Trim()
    if ($versionText -ne $ExpectedVersion) {
        Fail "unexpected --version output: $versionText (expected $ExpectedVersion)"
    }
    return $versionText
}

Assert-PackageFiles -Directory $Stage
$VersionText = Assert-PackageVersion -Directory $Stage

if (Test-Path -LiteralPath $Zip) {
    Remove-Item -LiteralPath $Zip -Force
}
Compress-Archive -Path $Stage -DestinationPath $Zip

$UnpackDir = Join-Path $Dist ".unpack-$PID"
if (Test-Path -LiteralPath $UnpackDir) {
    Remove-Item -LiteralPath $UnpackDir -Recurse -Force
}
New-Item -ItemType Directory -Path $UnpackDir -Force | Out-Null
try {
    Expand-Archive -LiteralPath $Zip -DestinationPath $UnpackDir -Force
    $Extracted = Join-Path $UnpackDir $StageName
    if (-not (Test-Path -LiteralPath $Extracted -PathType Container)) {
        Fail "archive does not contain $StageName/"
    }
    Assert-PackageFiles -Directory $Extracted
    $UnpackedVersion = Assert-PackageVersion -Directory $Extracted
    if ($UnpackedVersion -ne $VersionText) {
        Fail "unpacked --version output differs: $UnpackedVersion"
    }
} finally {
    if (Test-Path -LiteralPath $UnpackDir) {
        Remove-Item -LiteralPath $UnpackDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Write-Output $VersionText
Write-Output "packaged $Zip"
