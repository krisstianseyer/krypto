param(
  [string]$Version = "1.0.0",
  [string]$Tag = "v1.0.0",
  [string]$Repo = "krisstianseyer/krypto"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root "src-tauri\target\release"
$out = Join-Path $root "releases\$Version"
New-Item -ItemType Directory -Force $out | Out-Null

$installer = Get-ChildItem (Join-Path $target "bundle\nsis") -Filter "*_x64-setup.exe" |
  Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $installer) { throw "NSIS installer not found. Run npm run tauri build first." }
$portable = Join-Path $target "krypto.exe"
if (-not (Test-Path $portable)) { throw "Portable executable not found." }

$installerName = "Krypto_${Version}_x64-setup.exe"
$portableName = "Krypto_${Version}-portable.exe"
Copy-Item $installer.FullName (Join-Path $out $installerName) -Force
Copy-Item $portable (Join-Path $out $portableName) -Force

$signaturePath = "$($installer.FullName).sig"
if (-not (Test-Path $signaturePath)) { throw "Updater signature not found next to the installer." }
Copy-Item $signaturePath (Join-Path $out "$installerName.sig") -Force

$hashLines = @()
foreach ($name in @($portableName, $installerName)) {
  $hash = (Get-FileHash (Join-Path $out $name) -Algorithm SHA256).Hash.ToLowerInvariant()
  $hashLines += "$hash  $name"
}
$hashLines | Set-Content (Join-Path $out "Krypto_${Version}_SHA256SUMS.txt") -Encoding utf8NoBOM

$signature = Get-Content (Join-Path $out "$installerName.sig") -Raw
$notes = Get-Content (Join-Path $out "RELEASE_NOTES.md") -Raw -ErrorAction SilentlyContinue
if (-not $notes) { $notes = "Krypto $Version" }
$manifest = [ordered]@{
  version = $Version
  pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  notes = $notes
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{
      signature = $signature
      url = "https://github.com/$Repo/releases/download/$Tag/$installerName"
    }
  }
}
$manifest | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $out "latest.json") -Encoding utf8NoBOM

Get-ChildItem $out | Select-Object Name, Length
