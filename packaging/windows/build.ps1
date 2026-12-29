# Builds the Windows installer into target\release\bundle\nsis.
# Needs Node.js, for Tauri's command line.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Resolve-Path "$PSScriptRoot\..\.."
$binaries = "$root\crates\ui\binaries"
$target = (rustc --print host-tuple)

Push-Location $root
try {
    cargo build --release --locked -p asetek-companiond -p asetek-companion
    # Tauri expects the programs it embeds to be named after their target.
    New-Item -ItemType Directory -Force $binaries | Out-Null
    foreach ($name in 'asetek-companiond', 'asetek-companion') {
        Copy-Item "target\release\$name.exe" "$binaries\$name-$target.exe"
    }
    Set-Location crates\ui
    npx --yes '@tauri-apps/cli@2' build --config "$root\packaging\windows\bundle.json"
}
finally { Pop-Location }
