#!/usr/bin/env powershell

# This file is duct taped from https://github.com/denoland/deno_install/blob/master/install.ps1

$ErrorActionPreference = 'Stop'

if ($v) {
    $Version = "v${v}"
}

if ($Args.Length -eq 1) {
  $Version = $Args.Get(0)
}

$InstallDir = $env:DSM_INSTALL

if (!$InstallDir) {
    $InstallDir = "${Home}\.dsm"
}

# $env:PROCESSOR_ARCHITECTURE is the arch of the current process, which can be emulated. This is the real one
$Arch = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment').PROCESSOR_ARCHITECTURE

# Tried in order. Releases before v1.1.0 have no arm64 version
$Targets = switch ($Arch) {
  'ARM64' { 'aarch64-pc-windows-msvc.exe', 'x86_64-pc-windows-msvc.exe' }
  'x86' { , 'i686-pc-windows-msvc.exe' }
  default { , 'x86_64-pc-windows-msvc.exe' }
}

$BaseUrl = if (!$Version) {
  "https://github.com/Yakiyo/dsm/releases/latest/download"
} else {
  "https://github.com/Yakiyo/dsm/releases/download/${Version}"
}

if (!(Test-Path $InstallDir)) {
  New-Item $InstallDir -ItemType Directory | Out-Null
}

foreach ($Target in @($Targets)) {
  $DownloadUrl = "${BaseUrl}/dsm-${Target}"
  Write-Output "Downloading from ${DownloadUrl}"
  try {
    irm $DownloadUrl -OutFile "${InstallDir}\dsm.exe"
    break
  } catch {
    if ($Target -eq @($Targets)[-1]) { throw }
    Write-Output "Not available, trying the next one"
  }
}

$User = [System.EnvironmentVariableTarget]::User
$Path = [System.Environment]::GetEnvironmentVariable('Path', $User)
if (!(";${Path};".ToLower() -like "*;${InstallDir};*".ToLower())) {
  [System.Environment]::SetEnvironmentVariable('Path', "${Path};${InstallDir}", $User)
  $Env:Path += ";${InstallDir}"
}

Write-Output "Successfully installed dsm"

