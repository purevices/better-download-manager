[CmdletBinding()]
param(
  [ValidateSet("x64","arm64")][string]$Arch = "x64",
  [switch]$Signed,
  [switch]$StageOnly
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$target = if ($Arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
$nativeArch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
$path = "src-tauri/target/release"
$argsList = @("run","tauri","build","--","--ci")
if ($nativeArch -ne $Arch) {
  $argsList += @("--target",$target)
  $path = "src-tauri/target/$target/release"
}
if ($Arch -eq "arm64") { $argsList += @("--bundles","nsis") }
$cfg = Join-Path $root "src-tauri/target/bdm-$Arch.json"
if ($Signed) {
  if (!$env:BDM_UPDATER_PUBLIC_KEY -or !$env:TAURI_SIGNING_PRIVATE_KEY -or !$env:BDM_SIGN_COMMAND) {
    throw "Signed builds require a public updater key, private signing key and Windows signing command."
  }
  if (!$env:BDM_SIGN_COMMAND.Contains("%1")) { throw "The signing command must contain %1 for the artifact path." }
  $config = @{
    bundle = @{ createUpdaterArtifacts = $true; windows = @{ signCommand = $env:BDM_SIGN_COMMAND } }
    plugins = @{ updater = @{ pubkey = $env:BDM_UPDATER_PUBLIC_KEY.Trim() } }
  }
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $cfg) | Out-Null
  [IO.File]::WriteAllText($cfg, ($config | ConvertTo-Json -Depth 5))
  $argsList += @("--config",$cfg)
} elseif ($env:BDM_UPDATER_PUBLIC_KEY) {
  throw "Use -Signed when building with a production update key."
}
if (!$StageOnly) {
  & npm @argsList
  if ($LASTEXITCODE) { throw "Tauri build failed." }
}
$out = Join-Path $root "dist-release/$version/$Arch"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$prefix = "BetterDownloadManager-$version"
function Copy-BdmArtifact([string]$From, [string]$Name) {
  $files = @(Get-ChildItem -Path $From -File)
  if ($files.Count -ne 1) { throw "Expected one file matching $From, found $($files.Count)." }
  if ($Signed -and (Get-AuthenticodeSignature -LiteralPath $files[0].FullName).Status -ne "Valid") {
    throw "Windows signature was not valid for $From."
  }
  $dest = Join-Path $out $Name
  if (!$Signed -and (Test-Path -LiteralPath ($dest + ".sig"))) { throw "Refusing to overwrite a signed build." }
  Copy-Item -LiteralPath $files[0].FullName -Destination $dest -Force
  if ($Signed -and $From -match 'bundle') {
    Copy-Item -LiteralPath ($files[0].FullName + ".sig") -Destination ($dest + ".sig") -Force
  }
}
Copy-BdmArtifact "$path/better-download-manager.exe" "$prefix-portable-$Arch.exe"
Copy-BdmArtifact "$path/bundle/nsis/*_$($version)_$($Arch)-setup.exe" "$prefix-setup-$Arch.exe"
if ($Arch -eq "x64") { Copy-BdmArtifact "$path/bundle/msi/*_$($version)_$($Arch)_*.msi" "$prefix-$Arch.msi" }
Write-Output "Staged Windows $Arch build in $out"
