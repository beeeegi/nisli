param([string]$Out = (Join-Path $env:LOCALAPPDATA 'cef'))
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path -Parent $PSScriptRoot
$lock = Get-Content -Raw (Join-Path $root 'Cargo.lock')
$version = [regex]::Match($lock, 'name = "cef-dll-sys"\r?\nversion = "[^"+]*\+([^"]+)"').Groups[1].Value
if (-not $version) { throw 'cef-dll-sys is missing from Cargo.lock' }
$dest = Join-Path $Out "$version\cef_windows_x86_64"
if (Test-Path (Join-Path $dest 'archive.json')) { "cef $version is already in $Out"; return }
$cdn = 'https://cef-builds.spotifycdn.com'
$index = (Invoke-WebRequest -UseBasicParsing "$cdn/index.json").Content
$name = [regex]::Match($index, "cef_binary_$([regex]::Escape($version))\+[^`"]*_windows64_minimal\.tar\.bz2").Value
if (-not $name) { throw "cef $version is not on $cdn" }
New-Item -ItemType Directory -Force $Out | Out-Null
$curl = Join-Path $env:SystemRoot 'System32\curl.exe'
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
$url = "$cdn/$([uri]::EscapeDataString($name))"
$archive = Join-Path $Out $name
& $curl -fL -o $archive $url
if ($LASTEXITCODE -ne 0) { throw 'download failed' }
$want = (& $curl -fsSL "$url.sha1").Trim()
$got = (Get-FileHash -Algorithm SHA1 $archive).Hash.ToLower()
if ($got -ne $want) { Remove-Item -Force $archive; throw "sha1 mismatch: got $got, want $want" }
& $tar -xjf $archive -C $Out
if ($LASTEXITCODE -ne 0) { Remove-Item -Force $archive; throw 'unpack failed' }
$top = Join-Path $Out ($name -replace '\.tar\.bz2$', '')
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
Move-Item (Join-Path $top 'Release') $dest
Get-ChildItem (Join-Path $top 'Resources') | Move-Item -Destination $dest
foreach ($f in 'CMakeLists.txt', 'cmake', 'include', 'libcef_dll', 'CREDITS.html') { Move-Item (Join-Path $top $f) $dest }
[ordered]@{ type = 'minimal'; name = $name; sha1 = $want } | ConvertTo-Json | Set-Content -Encoding ascii (Join-Path $dest 'archive.json')
Remove-Item -Recurse -Force $top, $archive
"cef $version is in $Out, set CEF_PATH=$Out"
