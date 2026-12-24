# The exe of a release: target\public\Notchy.exe, without the paths (and so the user's name) of this computer.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$root = Split-Path $PSScriptRoot
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$flags = "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$env:USERPROFILE\.rustup=rustup", "--remap-path-prefix=$root=notchy", '-Clink-arg=/PDBALTPATH:%_PDB%'
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
cargo build --release -p notchy-native --target-dir target\public
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item target\public\release\notchy-native.exe target\public\Notchy.exe -Force

$bytes = [IO.File]::ReadAllBytes("$PSScriptRoot\target\public\Notchy.exe")
foreach ($text in [Text.Encoding]::ASCII.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes)) {
    foreach ($path in $env:USERPROFILE, $root) {
        if ($text.IndexOf($path, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "the exe still holds $path" }
    }
}
(Get-FileHash target\public\Notchy.exe -Algorithm SHA256).Hash
