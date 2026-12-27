# The Microsoft Store's package: target\store\<name>_<version>.msix. Unsigned: the Store signs it.
param(
    [string]$Name = 'AhmadGamalEldin.NotchyGlass',
    [string]$Publisher = 'CN=84B7D9C7-B373-4D99-A8FA-F9AB9B381678',
    [string]$PublisherName = 'Ahmad Gamal Eldin',
    [string]$DisplayName = 'Notchy Glass'
)
$ErrorActionPreference = 'Stop'
$next = Split-Path $PSScriptRoot
$root = Split-Path $next
Set-Location $next

# as release.ps1: the C runtime inside the exe, and no paths (and so no user's name) of this computer in it
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = ('-Ctarget-feature=+crt-static', "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$env:USERPROFILE\.rustup=rustup", "--remap-path-prefix=$root=notchy", '-Clink-arg=/PDBALTPATH:%_PDB%') -join [char]0x1f
cargo build --release -p notchy-native --features store --target-dir target\store\build
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$next\target\store\build\release\notchy-native.exe"))
if ($text.IndexOf('VCRUNTIME140', [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw 'the exe needs the Visual C++ runtime' }

$version = [regex]::Match((Get-Content crates\notchy-native\Cargo.toml -Raw), '(?m)^version = "([\d.]+)"').Groups[1].Value + '.0'
$layout = "$next\target\store\layout"
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory -Force "$layout\images", "$layout\licenses" | Out-Null
Copy-Item target\store\build\release\notchy-native.exe "$layout\Notchy.exe"
Copy-Item "$root\LICENSE" "$layout\licenses\LICENSE-GPL-3.0.txt"
Copy-Item assets\fonts\OFL.txt "$layout\licenses\ArefRuqaa-OFL.txt"
Copy-Item "$root\fonts\KFGQPC-LICENSE.txt" "$layout\licenses"
"Notchy is free software under the GNU GPL 3.0. Its source: https://github.com/VboGamal/notchy" | Set-Content "$layout\licenses\SOURCE.txt" -Encoding utf8

Add-Type -AssemblyName System.Drawing
$icon = [Drawing.Image]::FromFile("$root\build\icon.png")
foreach ($i in ('StoreLogo', 50), ('Square44', 44), ('Square150', 150)) {
    $b = New-Object Drawing.Bitmap $i[1], $i[1]
    $g = [Drawing.Graphics]::FromImage($b)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.DrawImage($icon, 0, 0, $i[1], $i[1])
    $g.Dispose()
    $b.Save("$layout\images\$($i[0]).png")
    $b.Dispose()
}
$icon.Dispose()

$xml = Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw -Encoding UTF8
foreach ($v in ('Name', $Name), ('Publisher', $Publisher), ('PublisherName', $PublisherName), ('DisplayName', $DisplayName), ('Version', $version)) {
    $xml = $xml.Replace("{$($v[0])}", $v[1])
}
[IO.File]::WriteAllText("$layout\AppxManifest.xml", $xml)

$msix = "$next\target\store\${Name}_$version.msix"
$pack = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" | Sort-Object FullName | Select-Object -Last 1
& $pack.FullName pack /o /d $layout /p $msix | Select-Object -Last 3
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$msix
