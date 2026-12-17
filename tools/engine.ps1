param([Parameter(Mandatory)][string]$Distrib, [string]$Out = (Join-Path $env:USERPROFILE '.local\share\cef-own'))
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$lock = Get-Content -Raw (Join-Path $root 'Cargo.lock')
$version = [regex]::Match($lock, 'name = "cef-dll-sys"\r?\nversion = "[^"+]*\+([^"]+)"').Groups[1].Value
if (-not $version) { throw 'cef-dll-sys is missing from Cargo.lock' }
$dest = Join-Path $Out "$version\cef_windows_x86_64"
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item (Join-Path $Distrib 'Release\*') $dest -Recurse
Copy-Item (Join-Path $Distrib 'Resources\*') $dest -Recurse
foreach ($f in 'CMakeLists.txt', 'cmake', 'include', 'libcef_dll', 'CREDITS.html') { Copy-Item (Join-Path $Distrib $f) $dest -Recurse }
[ordered]@{ type = 'minimal'; name = 'nisli-own-engine'; sha1 = '' } | ConvertTo-Json | Set-Content -Encoding ascii (Join-Path $dest 'archive.json')
"engine is in $Out, set CEF_PATH=$Out"
