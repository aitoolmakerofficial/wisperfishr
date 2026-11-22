<#
.SYNOPSIS
  Cut a rustyfish release (Semantic Versioning): bump, changelog, commit, tag, build, copy exe.

.EXAMPLE
  .\scripts\release.ps1 -Bump patch -OutDir ..\..\dist

.NOTES
  Requires: clean git tree, cargo in PATH, SHERPA_ONNX_LIB_DIR set (offline build).
  Steps: bump Cargo.toml -> build + test -> CHANGELOG "Unreleased" becomes the version ->
  commit "release: vX.Y.Z" -> annotated tag vX.Y.Z -> rebuild (embeds the clean version) ->
  copy exe to OutDir as rustyfish-X.Y.Z-win-x64.exe.
#>
param(
    [Parameter(Mandatory = $true)][ValidateSet('patch', 'minor', 'major')][string]$Bump,
    [string]$OutDir = 'target\dist'
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo

function Invoke-Checked([string]$what, [scriptblock]$cmd) {
    & $cmd
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}

if (-not $env:SHERPA_ONNX_LIB_DIR) { throw 'SHERPA_ONNX_LIB_DIR is not set (offline build needs local sherpa-onnx libs)' }
$status = git status --porcelain --untracked-files=no
if ($status) { throw "working tree is not clean:`n$status" }

# Current version from [package].
$cargo = Get-Content Cargo.toml -Raw
$m = [regex]::Match($cargo, '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"')
if (-not $m.Success) { throw 'version not found in Cargo.toml' }
$maj = [int]$m.Groups[1].Value; $min = [int]$m.Groups[2].Value; $pat = [int]$m.Groups[3].Value
switch ($Bump) {
    'major' { $maj++; $min = 0; $pat = 0 }
    'minor' { $min++; $pat = 0 }
    'patch' { $pat++ }
}
$new = "$maj.$min.$pat"
$tag = "v$new"
if (git tag --list $tag) { throw "tag $tag already exists" }
Write-Host "release $($m.Groups[1].Value).$($m.Groups[2].Value).$($m.Groups[3].Value) -> $new"

# Bump (first occurrence only = [package] version). Keep the file's bytes otherwise intact.
$cargo = ([regex]'(?m)^version\s*=\s*"\d+\.\d+\.\d+"').Replace($cargo, "version = `"$new`"", 1)
[IO.File]::WriteAllText((Join-Path $repo 'Cargo.toml'), $cargo)

# CHANGELOG: "## [Unreleased]" -> new version section, fresh Unreleased on top.
$changelogPath = Join-Path $repo 'CHANGELOG.md'
$changelog = [IO.File]::ReadAllText($changelogPath)
if ($changelog -notmatch '(?m)^## \[Unreleased\]') { throw 'CHANGELOG.md has no "## [Unreleased]" section' }
$date = Get-Date -Format 'yyyy-MM-dd'
$changelog = ([regex]'(?m)^## \[Unreleased\]').Replace($changelog, "## [Unreleased]`n`n## [$new] - $date", 1)
[IO.File]::WriteAllText($changelogPath, $changelog)

Invoke-Checked 'build' { cargo build --release --offline }
Invoke-Checked 'tests' { cargo test --offline -q }

Invoke-Checked 'commit' { git add Cargo.toml Cargo.lock CHANGELOG.md }
Invoke-Checked 'commit' { git commit -q -m "release: $tag" }
Invoke-Checked 'tag' { git tag -a $tag -m "rustyfish $new" }

# Rebuild so the binary embeds the clean tagged version.
Invoke-Checked 'release build' { cargo build --release --offline }

$out = if ([IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $repo $OutDir }
New-Item -ItemType Directory -Force $out | Out-Null
$exe = Join-Path $out "rustyfish-$new-win-x64.exe"
Copy-Item (Join-Path $repo 'target\release\rustyfish.exe') $exe -Force
Write-Host "released $tag -> $exe"
