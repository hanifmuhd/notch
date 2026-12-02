# Installs or updates Claude Notch for the current user (no admin rights). Run in PowerShell:
#   irm https://raw.githubusercontent.com/hanifmuhd/notch/main/install.ps1 | iex
$ErrorActionPreference = 'Stop'
$setup = Join-Path $env:TEMP 'ClaudeNotch-setup.exe'
Write-Host 'Downloading Claude Notch...'
curl.exe -fL -o $setup 'https://github.com/hanifmuhd/notch/releases/latest/download/ClaudeNotch-setup.exe'
if ($LASTEXITCODE -ne 0) { throw 'Download failed. Check your internet connection and try again.' }
Write-Host 'Installing...'
$p = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
Remove-Item $setup
$exe = "$env:LOCALAPPDATA\Claude Notch\claude-notch.exe"
if ($p.ExitCode -ne 0 -or -not (Test-Path $exe)) { throw "The installer did not finish (exit code $($p.ExitCode)). Run ClaudeNotch-setup.exe from the latest release instead." }
Start-Process $exe
Write-Host 'Claude Notch is installed and running.'
