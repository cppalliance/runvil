# One install cell of installers.yml on Windows: installs Workshop with the
# NSIS setup, checks that it is present, loads its plugins, and serves its
# page, or checks rejected component lists.
#
# Usage: cell.ps1 <setup> <selection> <version>
#   <setup>      the NSIS -setup.exe
#   <selection>  workshop or rejections
#   <version>    the version Workshop must print
#
# Environment:
#   CELL_LOGS    write the logs here (default: a new temporary directory)
param(
  [Parameter(Mandatory = $true, Position = 0)][string]$Setup,
  [Parameter(Mandatory = $true, Position = 1)][string]$Selection,
  [Parameter(Mandatory = $true, Position = 2)][string]$Version
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Fail([string]$Message) {
  throw "cell: $Message"
}

if (-not (Test-Path -LiteralPath $Setup -PathType Leaf)) { Fail "setup $Setup does not exist" }
$Setup = (Resolve-Path -LiteralPath $Setup).Path
$selections = @{
  'workshop'   = @{ List = 'workshop'; Workshop = $true }
  'rejections' = $null
}
if (-not $selections.ContainsKey($Selection)) {
  Fail "selection must be workshop or rejections; got '$Selection'"
}
$want = $selections[$Selection]

$root = Join-Path $env:LOCALAPPDATA 'Runvil'
$profileDir = Join-Path $env:USERPROFILE '.runvil'
$workshopExe = Join-Path $root 'runvil-workshop.exe'
# The libraries of the std Plugin, the bashkit Plugin, and the web Plugin
# install with Workshop, in its Plugin directory. Each is listed with the
# name its Plugin reports.
$plugins = @(
  @{ Name = 'std'; Library = Join-Path $root 'plugins\plugin_std.dll' },
  @{ Name = 'bashkit'; Library = Join-Path $root 'plugins\plugin_bashkit.dll' },
  @{ Name = 'web'; Library = Join-Path $root 'plugins\plugin_web.dll' })
$logs = $env:CELL_LOGS
if (-not $logs) { $logs = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName()) }
New-Item -ItemType Directory -Force -Path $logs | Out-Null
Write-Host "cell: $Selection on Windows, logs in $logs"

function Invoke-Setup([string[]]$Arguments) {
  Write-Host "cell: running the setup with $($Arguments -join ' ')"
  # Not -Wait, which waits for every descendant too, so a process the setup
  # leaves running would hang the cell without a message. Reading Handle
  # at once caches the process handle while the setup runs, so ExitCode
  # stays readable after the exit; a precaution here, since the reported
  # cases use -NoNewWindow or -RedirectStandard*:
  # https://github.com/PowerShell/PowerShell/issues/5421
  $process = Start-Process -FilePath $Setup -ArgumentList $Arguments -PassThru
  $null = $process.Handle
  if (-not $process.WaitForExit(15 * 60 * 1000)) { Fail "the setup with $($Arguments -join ' ') did not exit within 15 minutes" }
  return $process.ExitCode
}

function Get-Started {
  @(Get-Process -Name 'runvil-workshop' -ErrorAction SilentlyContinue)
}

function Stop-Started {
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($true) {
    $running = @(Get-Started)
    foreach ($process in $running) {
      Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    }
    foreach ($process in $running) {
      Wait-Process -Id $process.Id -Timeout 30 -ErrorAction SilentlyContinue
    }
    $left = @(Get-Started)
    if ($left.Count -eq 0) {
      if ($clock.Elapsed.TotalSeconds -ge 1) {
        Write-Host ('cell: Workshop took {0:N1} seconds to stop' -f $clock.Elapsed.TotalSeconds)
      }
      return
    }
    if ($clock.Elapsed.TotalSeconds -ge 120) {
      $names = ($left | ForEach-Object { "$($_.ProcessName) (pid $($_.Id))" }) -join ', '
      Fail "Workshop must stop, but after 120 seconds these still run: $names"
    }
    Start-Sleep -Milliseconds 100
  }
}

function Test-Presence([string]$Name, [bool]$Wanted, [string]$Path) {
  $exists = Test-Path -LiteralPath $Path
  if ($Wanted -and -not $exists) { Fail "$Name was selected, but $Path is missing" }
  if (-not $Wanted -and $exists) { Fail "$Name was not selected, but $Path exists" }
}

function Get-ModelFiles {
  @(Get-ChildItem -LiteralPath (Join-Path $profileDir 'models') -Recurse -File -ErrorAction SilentlyContinue)
}

function Test-Selection($Want) {
  # 1. Install at the default location.
  $code = Invoke-Setup @('/S', "/COMPONENTS=$($Want.List)")
  if ($code -ne 0) { Fail "the setup exited $code, required 0" }

  # 2. Workshop and its Plugins are present, and the install downloaded
  # nothing.
  Test-Presence 'Workshop' $Want.Workshop $workshopExe
  foreach ($plugin in $plugins) {
    Test-Presence "Workshop's $($plugin.Name) Plugin" $Want.Workshop $plugin.Library
  }
  $downloaded = @(Get-ModelFiles)
  if ($downloaded.Count -ne 0) { Fail "the install must download nothing, but models exist: $($downloaded.FullName -join ', ')" }

  # 3. Workshop prints the version and loads its Plugins.
  $output = (& $workshopExe --version | Out-String).Trim()
  $expected = "runvil-workshop $Version"
  if ($output -ne $expected) { Fail "$workshopExe --version printed '$output', required '$expected'" }

  $stderr = Join-Path $logs 'plugins.stderr.log'
  $listed = (& $workshopExe --plugins 2>$stderr | Out-String).Trim()
  foreach ($plugin in $plugins) {
    if ($listed -notmatch "(?m)^$($plugin.Name) \d") {
      $reason = if (Test-Path -LiteralPath $stderr) { (Get-Content -LiteralPath $stderr -Raw) } else { '' }
      Fail "$workshopExe --plugins must list the $($plugin.Name) Plugin; it printed '$listed' and exited $LASTEXITCODE. stderr: $reason"
    }
  }
  Write-Host "cell: Workshop loads its Plugins ($($listed -replace '\s+', ' '))"

  # 4. Workshop serves its page.
  New-Item -ItemType Directory -Force -Path $profileDir | Out-Null
  $stdout = Join-Path $logs 'workshop.stdout.log'
  $stderr = Join-Path $logs 'workshop.stderr.log'
  $workshop = Start-Process $workshopExe -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
  # With -RedirectStandard*, ExitCode stays empty unless the handle is
  # cached first: https://github.com/PowerShell/PowerShell/issues/5421
  $null = $workshop.Handle
  $port = $null
  foreach ($attempt in 1..120) {
    $workshop.Refresh()
    if ($workshop.HasExited) { Fail "Workshop exited with code $($workshop.ExitCode) before serving its page; see $stdout and $stderr" }
    $ports = @(Get-NetTCPConnection -State Listen -OwningProcess $workshop.Id -ErrorAction SilentlyContinue |
        Where-Object { $_.LocalAddress -eq '127.0.0.1' } | Select-Object -ExpandProperty LocalPort -Unique)
    foreach ($candidate in $ports) {
      try {
        $response = Invoke-WebRequest -Uri "http://127.0.0.1:$candidate/" -TimeoutSec 2
        if ($response.Content -match '<title>Runvil</title>') {
          $port = $candidate
          break
        }
      } catch {
      }
    }
    if ($port) { break }
    Start-Sleep -Seconds 1
  }
  if (-not $port) { Fail 'Workshop never served <title>Runvil</title> on a loopback port within 120 seconds' }
  $script = Join-Path $logs 'app.js'
  Invoke-WebRequest -Uri "http://127.0.0.1:$port/app.js" -OutFile $script
  $size = (Get-Item -LiteralPath $script).Length
  # The minified workbench is about 2.5 MB.
  if ($size -eq 0 -or $size -ge 3000000) { Fail "app.js must be under 3000000 bytes; it is $size" }
  Write-Host "cell: Workshop serves its page on port $port"
}

try {
  switch ($Selection) {
    'rejections' {
      foreach ($list in @('stt', 'bogus')) {
        $code = Invoke-Setup @('/S', "/COMPONENTS=$list")
        if ($code -ne 2) { Fail "/COMPONENTS=$list must exit 2; it exited $code" }
        if (Test-Path -LiteralPath $root) { Fail "/COMPONENTS=$list must install nothing, but $root exists" }
      }
    }
    default {
      Test-Selection $want
    }
  }
  Write-Host "cell: $Selection passed"
} finally {
  # A failure to stop here must not hide the failure that came first.
  try { Stop-Started } catch { Write-Host $_.Exception.Message }
  $profileLogs = Join-Path $profileDir 'logs'
  if (Test-Path -LiteralPath $profileLogs) {
    Copy-Item -LiteralPath $profileLogs -Destination (Join-Path $logs 'runvil-logs') -Recurse -Force -ErrorAction SilentlyContinue
  }
}
