param([string]$Url = '', [string]$Out = '')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$bin = Join-Path $root 'target\release'
if (-not $Out) { $Out = Join-Path $root 'dist' }
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$stage = Join-Path $Out "nisli-$version"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
$files = @('nisli.exe', 'nisli.dll', 'libcef.dll', 'chrome_elf.dll', 'd3dcompiler_47.dll', 'dxcompiler.dll', 'vk_swiftshader.dll', 'vk_swiftshader_icd.json', 'vulkan-1.dll', 'icudtl.dat', 'v8_context_snapshot.bin', 'resources.pak', 'chrome_100_percent.pak', 'chrome_200_percent.pak')
foreach ($f in $files) {
  $src = Join-Path $bin $f
  if (-not (Test-Path $src)) { throw "missing $f, run a release build first" }
  Copy-Item $src $stage
}
Copy-Item -Recurse (Join-Path $bin 'locales') (Join-Path $stage 'locales')
$zip = Join-Path $Out "nisli-$version.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
& (Join-Path $env:SystemRoot 'System32\tar.exe') -a -cf $zip -C $stage .
if ($LASTEXITCODE -ne 0) { throw 'zip failed' }
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
$link = if ($Url) { $Url.TrimEnd('/') + "/nisli-$version.zip" } else { "nisli-$version.zip" }
$feed = [ordered]@{ version = $version; url = $link; sha256 = $hash } | ConvertTo-Json
[IO.File]::WriteAllText((Join-Path (Resolve-Path $Out) 'latest.json'), $feed, (New-Object Text.UTF8Encoding $false))
Remove-Item -Recurse -Force $stage
"packed $zip"
"sha256 $hash"
