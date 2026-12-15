param([string]$Zip = '', [string]$Out = '')
$ErrorActionPreference = 'Stop'
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
$root = Split-Path -Parent $PSScriptRoot
if (-not $Out) { $Out = Join-Path $root 'dist' }
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $Zip) { $Zip = Join-Path $Out "nisli-$version.zip" }
if (-not (Test-Path $Zip)) { throw "missing $Zip, run tools\pack.ps1 first" }
$work = Join-Path ([IO.Path]::GetTempPath()) "nisli-setup-$version"
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force $work | Out-Null
$stage = Join-Path $work 'app'
New-Item -ItemType Directory -Force $stage | Out-Null
& $tar -xf $Zip -C $stage
if ($LASTEXITCODE -ne 0) { throw 'unzip failed' }
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
$crt = Get-ChildItem (Join-Path $vs 'VC\Redist\MSVC') -Recurse -Directory -Filter 'Microsoft.VC14*.CRT' | Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $crt) { throw 'vc runtime not found' }
foreach ($f in 'vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll') {
  $src = Join-Path $crt.FullName $f
  if (Test-Path $src) { Copy-Item $src $stage -Force }
}
$payload = Join-Path $work 'payload.zip'
& $tar -a -cf $payload -C $stage .
if ($LASTEXITCODE -ne 0) { throw 'payload zip failed' }
$env:NISLI_VERSION = $version
Push-Location (Join-Path $root 'installer')
cargo build --release
if ($LASTEXITCODE -ne 0) { Pop-Location; throw 'installer build failed' }
Pop-Location
$stub = [IO.File]::ReadAllBytes((Join-Path $root 'installer\target\release\nisli-setup.exe'))
$data = [IO.File]::ReadAllBytes($payload)
$exe = Join-Path $Out "nisli-setup-$version.exe"
$fs = [IO.File]::Open($exe, 'Create')
$fs.Write($stub, 0, $stub.Length)
$fs.Write($data, 0, $data.Length)
$fs.Write([BitConverter]::GetBytes([uint64]$data.Length), 0, 8)
$magic = [Text.Encoding]::ASCII.GetBytes('NISLIPAY')
$fs.Write($magic, 0, 8)
$fs.Close()
Remove-Item -Recurse -Force $work
"built $exe"
"sha256 " + (Get-FileHash -Algorithm SHA256 $exe).Hash.ToLower()
