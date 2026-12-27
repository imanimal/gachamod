# gachamod from source, as administrator, on this PC's real gachamod data:
#   npm run app:admin              build, start, then Enter builds again after Rust changes
#   npm run app:admin -- -BuildOnly   only build, so the next start is quick
# `npm run app` can't do this: Windows keeps the keys of a program that isn't an administrator away from games that are
# (docs/ingame.md, "Games that run as administrator"), and it starts the app again whenever a Rust file changes, also in
# the middle of a test. Here only gachamod gets the rights, not npm, Vite or cargo, and Windows asks at every start.
# Changes under src show after a refresh of the window (Ctrl+R), so nothing reloads in the middle of a test. With -Live
# they show at once, as in `npm run app`.
param([switch]$BuildOnly, [switch]$Live)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$built = Join-Path $root 'target\debug\gachamod.exe'
$folder = Join-Path $root 'target\dev-admin'
$exe = Join-Path $folder 'gachamod.exe'

function Wait-Closed {
  $told = $false
  while (Get-Process gachamod -ErrorAction SilentlyContinue) {
    if (-not $told) { Write-Host "`nQuit gachamod first: right-click its icon next to the clock, then Quit." -ForegroundColor Yellow; $told = $true }
    Start-Sleep -Milliseconds 700
  }
}

function Build-App {
  # one heavy job at a time on this PC, and this one goes first
  $queue = Join-Path $root 'work\build\tools\one.mjs'; $first = Join-Path $root 'work\build\tools\one.first'
  $mine = $false
  if (Test-Path $queue) {
    if (-not (Test-Path $first)) { [IO.File]::WriteAllText($first, "cargo build -p gachamod`n"); $mine = $true }
    try { node $queue 'cargo build -p gachamod' } finally { if ($mine) { Remove-Item $first -ErrorAction SilentlyContinue } }
  } else { cargo build -p gachamod }
  return ($LASTEXITCODE -eq 0)
}

function Confirm-Start {
  # work/build/tools/dev.hold: why this state shouldn't run on real mods yet. The answer stays with whoever is at the PC
  $hold = Join-Path $root 'work\build\tools\dev.hold'
  if (-not (Test-Path $hold)) { return }
  Write-Host "`n$(Get-Content $hold -Raw)" -ForegroundColor Yellow
  Read-Host 'Ctrl+C stops here. Enter starts it anyway' | Out-Null
}

function Copy-App {
  # a copy, so the next build can replace the original while this one runs
  New-Item -ItemType Directory -Force $folder | Out-Null
  $bytes = [IO.File]::ReadAllBytes($built)
  # "subsystem" in the program's header, 3 (console) to 2 (windowed): no black window beside gachamod
  $at = [BitConverter]::ToInt32($bytes, 0x3c) + 92
  if ($bytes[$at] -eq 3) { $bytes[$at] = 2 }
  [IO.File]::WriteAllBytes($exe, $bytes)
  # the command line looks for gachamod in its own folder. One that is in use stays as it is
  Copy-Item (Join-Path $root 'target\debug\gachamod-cli.exe') $folder -Force -ErrorAction SilentlyContinue
}

function Save-Data {
  # what gachamod changes, as it was before today's first start from source: its database, and for each game the
  # loader's d3dx inis and the inis in Mods with their folders, whose names say what is on
  $from = Join-Path $env:APPDATA 'app.gachamod.desktop'
  $to = Join-Path $root "work\backups\before-dev-$(Get-Date -Format 'yyyy-MM-dd')"
  if ((Test-Path $to) -or -not (Test-Path "$from\gachamod.sqlite")) { return }
  # under another name until it is whole
  $part = "$to.part"
  if (Test-Path $part) { cmd /c rmdir /s /q "\\?\$part" }
  New-Item -ItemType Directory -Force $part | Out-Null
  Copy-Item "$from\gachamod.sqlite*" $part
  foreach ($mods in Get-Item "$env:APPDATA\XXMI Launcher\*MI\Mods" -ErrorAction SilentlyContinue) {
    $game = Join-Path $part "mods\$($mods.Parent.Name)"
    New-Item -ItemType Directory -Force $game | Out-Null
    Copy-Item "$($mods.Parent.FullName)\d3dx*.ini" $game
    robocopy $mods.FullName (Join-Path $game 'Mods') *.ini *.json /S /XJ /R:0 /W:0 /MT:8 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Couldn't save the mods of $($mods.Parent.Name), so nothing was started." }
  }
  Rename-Item $part $to
  Write-Host "Saved your database, and which mods are on with their settings, to $to"
}

function Test-Server { [bool](Get-NetTCPConnection -LocalPort 1420 -State Listen -ErrorAction SilentlyContinue) }

if ($BuildOnly) {
  if (Build-App | Select-Object -Last 1) { Write-Host 'Built.'; exit 0 }
  exit 1
}

$server = $null
try {
  if (Test-Server) { Write-Host 'Using the dev server that already runs on port 1420.' }
  else {
    if (-not $Live) { $env:GACHAMOD_DEV_STILL = '1' }
    $server = Start-Process node 'node_modules/vite/bin/vite.js' -NoNewWindow -PassThru
    for ($i = 0; $i -lt 60 -and -not (Test-Server); $i++) { Start-Sleep -Milliseconds 500 }
    if (-not (Test-Server)) { throw 'The dev server did not start on port 1420.' }
  }
  while ($true) {
    if (Build-App | Select-Object -Last 1) {
      Wait-Closed
      Confirm-Start
      Save-Data
      Copy-App
      try { Start-Process $exe -Verb RunAs; Write-Host "`ngachamod is starting from source, as administrator." -ForegroundColor Green }
      catch { Write-Host "`nNot started: $($_.Exception.Message)" -ForegroundColor Yellow }
    } else { Write-Host "`nThe build failed, so nothing was started. The reason is above." -ForegroundColor Red }
    Read-Host "`nEnter builds the Rust changes in and starts again. Ctrl+C stops the dev server" | Out-Null
  }
} finally {
  if ($server -and -not $server.HasExited) { Stop-Process -Id $server.Id -ErrorAction SilentlyContinue }
}
