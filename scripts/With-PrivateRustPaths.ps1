# Run a build command with reproducible, non-personal Rust source paths.
# Symbols and file/line information are retained. Debuggers can map /meroa,
# /cargo-home and /rustup-home back to the local source directories.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Command,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$CommandArguments
)

$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$previousFlags = [Environment]::GetEnvironmentVariable('CARGO_ENCODED_RUSTFLAGS', 'Process')
$previousRustFlags = [Environment]::GetEnvironmentVariable('RUSTFLAGS', 'Process')
$flags = [System.Collections.Generic.List[string]]::new()
if ($previousFlags) {
    $flags.AddRange([string[]]$previousFlags.Split([char]31))
} elseif ($previousRustFlags) {
    # Cargo uses whitespace separation for RUSTFLAGS; keep its existing semantics.
    $flags.AddRange([string[]]($previousRustFlags -split '\s+' | Where-Object { $_ }))
}

$userDirectory = [Environment]::GetFolderPath('UserProfile')
$cargoDirectory = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $userDirectory '.cargo' }
$rustupDirectory = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $userDirectory '.rustup' }
# Rust uses the last matching rule. More specific mappings follow the user root.
$mappings = @(
    @($userDirectory, '/build-user'),
    @($cargoDirectory, '/cargo-home'),
    @($rustupDirectory, '/rustup-home'),
    @($projectRoot, '/meroa')
)
foreach ($mapping in $mappings) {
    if (-not $mapping[0]) { continue }
    $prefix = [System.IO.Path]::GetFullPath($mapping[0]).TrimEnd('\', '/')
    $flags.Add("--remap-path-prefix=$prefix=$($mapping[1])")
    $flags.Add("--remap-path-prefix=$($prefix.Replace('\', '/'))=$($mapping[1])")
}

try {
    $env:CARGO_ENCODED_RUSTFLAGS = [string]::Join([char]31, $flags)
    & $Command @CommandArguments
    if ($LASTEXITCODE -ne 0) { throw "Build command failed with exit code $LASTEXITCODE" }
} finally {
    [Environment]::SetEnvironmentVariable('CARGO_ENCODED_RUSTFLAGS', $previousFlags, 'Process')
}
