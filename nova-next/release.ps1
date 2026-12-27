# The exe of a release: target\public\Notchy.exe, without the paths (and so the user's name) of this computer.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$root = Split-Path $PSScriptRoot
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
# these flags take the place of .cargo\config.toml's, so the C runtime goes inside the exe from here:
# without it the exe needs VCRUNTIME140.dll, and doesn't open on a computer that lacks it
$flags = '-Ctarget-feature=+crt-static', "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$env:USERPROFILE\.rustup=rustup", "--remap-path-prefix=$root=notchy", '-Clink-arg=/PDBALTPATH:%_PDB%'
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
if ([Text.Encoding]::ASCII.GetString($bytes).IndexOf('VCRUNTIME140', [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw 'the exe needs the Visual C++ runtime' }
# update.txt beside it, signed: what an app already out there asks for. Both go on the release.
$env:NOTCHY_KEY = if ($env:NOTCHY_KEY) { $env:NOTCHY_KEY } else { "$(Split-Path $root)\notchy-key\update.key" }
if (-not (Test-Path $env:NOTCHY_KEY)) { throw "no signing key at $env:NOTCHY_KEY" }
$env:NOTCHY_SIGN = "$PSScriptRoot\target\public\Notchy.exe"
Remove-Item target\public\update.txt -ErrorAction SilentlyContinue
cargo test --release -p notchy-native sign_release -- --ignored
if ($LASTEXITCODE -or -not (Test-Path target\public\update.txt)) { throw 'not signed' }
(Get-FileHash target\public\Notchy.exe -Algorithm SHA256).Hash
