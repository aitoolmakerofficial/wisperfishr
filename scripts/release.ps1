<#
.SYNOPSIS
  Cut a rustyfish release (Semantic Versioning): bump, changelog, commit, tag, build, copy exe.

.EXAMPLE
  .\scripts\release.ps1 -Bump patch -OutDir ..\..\dist
  .\scripts\release.ps1 -Bump resume -OutDir ..\..\dist

.NOTES
  Requires: clean git tree, cargo in PATH, SHERPA_ONNX_LIB_DIR set (offline build); a minor or
  major release also needs whats-new\<version>.<lang>.md for every interface language.
  Steps: bump Cargo.toml -> build + test -> CHANGELOG "Unreleased" becomes the version ->
  commit "release: vX.Y.Z" -> annotated tag vX.Y.Z -> rebuild (embeds the clean version) ->
  copy exe to OutDir as WhisperFish-R-X.Y.Z-win-x64.exe.
#>
param(
    [Parameter(Mandatory = $true)][ValidateSet('patch', 'minor', 'major', 'resume')][string]$Bump,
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
if (-not (Test-Path -LiteralPath $env:SHERPA_ONNX_LIB_DIR -PathType Container)) {
    throw "SHERPA_ONNX_LIB_DIR does not exist: $env:SHERPA_ONNX_LIB_DIR"
}

# Check before changing the version: Windows cannot replace a running executable.
$buildExe = Join-Path $repo 'target\release\rustyfish.exe'
$running = Get-Process -Name rustyfish -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -and [string]::Equals($_.Path, $buildExe, [StringComparison]::OrdinalIgnoreCase)
}
if ($running) {
    throw 'rustyfish.exe from target\release is running. Close the app (or run kill-rf.bat), then retry the same command.'
}
if (Test-Path -LiteralPath $buildExe) {
    try {
        $handle = [IO.File]::Open($buildExe, 'Open', 'ReadWrite', 'None')
        $handle.Dispose()
    } catch {
        throw 'Cannot replace target\release\rustyfish.exe. Close the app (or run kill-rf.bat), then retry the same command.'
    }
}

$status = @(git status --porcelain --untracked-files=no)
if ($LASTEXITCODE -ne 0) { throw 'git status failed' }
if ($Bump -ne 'resume' -and $status.Count) {
    throw "working tree is not clean. If a release failed after the version bump, run release-rf.bat resume.`n$status"
}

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
$existingTag = git tag --list $tag
if ($LASTEXITCODE -ne 0) { throw 'git tag lookup failed' }
$releaseFiles = @('Cargo.toml', 'Cargo.lock', 'CHANGELOG.md')
$changelogPath = Join-Path $repo 'CHANGELOG.md'
$changelog = [IO.File]::ReadAllText($changelogPath)

if ($Bump -eq 'resume') {
    if ($changelog -notmatch "(?m)^## \[$([regex]::Escape($new))\] - \d{4}-\d{2}-\d{2}\r?$") {
        throw "No prepared CHANGELOG section for $new; cannot resume."
    }
    # Include this recovery tool fix in the release commit, but never unrelated edits.
    $releaseFiles += 'scripts/release.ps1'
    $changed = @(git diff --name-only HEAD)
    if ($LASTEXITCODE -ne 0) { throw 'git diff failed' }
    $unmerged = @(git ls-files -u)
    if ($LASTEXITCODE -ne 0 -or $unmerged.Count) { throw 'Cannot resume with unresolved git conflicts' }
    $unexpected = @($changed | Where-Object { $_ -notin $releaseFiles })
    if ($unexpected.Count) { throw "Commit unrelated changes before resuming:`n$unexpected" }
    if ($existingTag) {
        $tagCommit = git rev-list -n 1 $tag
        if ($LASTEXITCODE -ne 0) { throw 'git tag resolution failed' }
        $headCommit = git rev-parse HEAD
        if ($LASTEXITCODE -ne 0) { throw 'git HEAD lookup failed' }
        if ($tagCommit -ne $headCommit -or $status.Count) {
            throw "$tag already exists; resume requires its exact commit and a clean working tree."
        }
    } elseif ('Cargo.toml' -notin $changed) {
        $subject = git log -1 --format=%s
        if ($LASTEXITCODE -ne 0 -or $subject -ne "release: $tag" -or $status.Count) {
            throw 'No pending version bump or clean release commit to resume.'
        }
    } else {
        $previousCargo = (git show HEAD:Cargo.toml) -join "`n"
        if ($LASTEXITCODE -ne 0) { throw 'Cannot read committed Cargo.toml' }
        $previousVersion = [regex]::Match($previousCargo, '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"').Groups[1].Value
        if (-not $previousVersion -or $previousVersion -eq $new) {
            throw 'Cargo.toml does not contain a pending version bump.'
        }
    }
    Write-Host "resuming release $tag (no version bump)"
} else {
    if ($existingTag) { throw "tag $tag already exists" }
    if ($changelog -notmatch '(?m)^## \[Unreleased\]') { throw 'CHANGELOG.md has no "## [Unreleased]" section' }
    if ($Bump -in 'minor', 'major') {
        $missing = @('ru', 'en', 'de', 'el', 'sk') | Where-Object { -not (Test-Path (Join-Path $repo "whats-new\$new.$_.md")) }
        if ($missing.Count) { throw "Release notes missing: whats-new\$new.<lang>.md for $($missing -join ', ') (patch releases may skip them)" }
    }
    Write-Host "release $($m.Groups[1].Value).$($m.Groups[2].Value).$($m.Groups[3].Value) -> $new"

# Bump (first occurrence only = [package] version). Keep the file's bytes otherwise intact.
$cargo = ([regex]'(?m)^version\s*=\s*"\d+\.\d+\.\d+"').Replace($cargo, "version = `"$new`"", 1)
[IO.File]::WriteAllText((Join-Path $repo 'Cargo.toml'), $cargo)

# CHANGELOG: "## [Unreleased]" -> new version section, fresh Unreleased on top.
$date = Get-Date -Format 'yyyy-MM-dd'
$changelog = ([regex]'(?m)^## \[Unreleased\]').Replace($changelog, "## [Unreleased]`n`n## [$new] - $date", 1)
[IO.File]::WriteAllText($changelogPath, $changelog)
}

Invoke-Checked 'build' { cargo build --release --offline }
Invoke-Checked 'tests' { cargo test --offline -q }

if (-not $existingTag) {
    if ($status.Count -or $Bump -ne 'resume') {
        Invoke-Checked 'stage release' { git add -- $releaseFiles }
        Invoke-Checked 'commit' { git commit -q -m "release: $tag" }
    }
    Invoke-Checked 'tag' { git tag -a $tag -m "rustyfish $new" }
}

# Rebuild so the binary embeds the clean tagged version.
Invoke-Checked 'release build' { cargo build --release --offline }

$out = if ([IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $repo $OutDir }
New-Item -ItemType Directory -Force $out | Out-Null
$exe = Join-Path $out "WhisperFish-R-$new-win-x64.exe"
Copy-Item (Join-Path $repo 'target\release\rustyfish.exe') $exe -Force
Write-Host "released $tag -> $exe"
