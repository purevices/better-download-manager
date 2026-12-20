$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root
$version = (Get-Content extension/manifest.json -Raw | ConvertFrom-Json).version
$dst = Join-Path $root "dist-release/$version/extensions"
New-Item -ItemType Directory -Force -Path $dst | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -AssemblyName System.IO.Compression
foreach ($browser in @("chromium","firefox")) {
  $manifest = if ($browser -eq "firefox") { "packaging/firefox/manifest.json" } else { "extension/manifest.json" }
  $zip = Join-Path $dst "BetterDownloadManager-$version-$browser.zip"
  $stream = [IO.File]::Create($zip)
  $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create)
  try {
    foreach ($name in @("manifest.json","background.js","bypass.js","popup.js","popup.html","popup.css","icons/icon16.png","icons/icon32.png","icons/icon48.png","icons/icon128.png","fonts/inter-latin.woff2","fonts/geist-mono-latin.woff2")) {
      $src = if ($name -eq "manifest.json") { $manifest } else { "extension/$name" }
      [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,(Join-Path $root $src),$name) | Out-Null
    }
  } finally { $archive.Dispose(); $stream.Dispose() }
  Write-Output $zip
}
