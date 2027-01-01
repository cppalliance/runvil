# Verifies the Windows Runvil Suite Qt IFW installer end-to-end:
# 1. Silent install into an isolated temp root.
# 2. Checks all installed binaries, Start Menu shortcuts, and zero speech files.
# 3. Smoke-tests installed binaries (--version / launcher check).
# 4. Runs a live CLI upgrade while `runvil serve` is active against a local HTTP server.
# 5. Runs a clean Qt IFW maintenancetool purge while preserving `~/.runvil/keep-me`.
param(
    [Parameter(Mandatory = $true)][string]$Installer,
    [Parameter(Mandatory = $true)][string]$CliArchive,
    [string]$InstallScript = "install.ps1"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Fail([string]$Message) {
    throw "suite-cell: $Message"
}

if (-not (Test-Path -LiteralPath $Installer -PathType Leaf)) { Fail "installer not found: $Installer" }
if (-not (Test-Path -LiteralPath $CliArchive -PathType Leaf)) { Fail "CLI archive not found: $CliArchive" }
if (-not (Test-Path -LiteralPath $InstallScript -PathType Leaf)) { Fail "install script not found: $InstallScript" }

$Installer = (Resolve-Path -LiteralPath $Installer).Path
$CliArchive = (Resolve-Path -LiteralPath $CliArchive).Path
$InstallScript = (Resolve-Path -LiteralPath $InstallScript).Path

$logs = if ($env:CELL_LOGS) { $env:CELL_LOGS } else { Join-Path ([IO.Path]::GetTempPath()) ("runvil-suite-logs-" + [Guid]::NewGuid().ToString("N")) }
New-Item -ItemType Directory -Force -Path $logs | Out-Null

$cellTmp = Join-Path ([IO.Path]::GetTempPath()) ("runvil-suite-cell-" + [Guid]::NewGuid().ToString("N"))
$cellRoot = Join-Path $cellTmp "install"
$runDir = Join-Path $cellTmp "run"
$httpRoot = Join-Path $cellTmp "http"
New-Item -ItemType Directory -Force -Path $runDir, $httpRoot | Out-Null

$profileDir = Join-Path $env:USERPROFILE ".runvil"
$sentinel = Join-Path $profileDir "keep-me"
$sentinelValue = "runvil-suite-uninstall-sentinel"

$daemonProc = $null
$httpProc = $null
$origRunDir = $env:RUNVIL_RUN_DIR
$origBaseUrl = $env:RUNVIL_RELEASES_BASE_URL
$origSkipServiceInstall = $env:RUNVIL_SKIP_SERVICE_INSTALL
$hasOnnxRuntime = if ($env:HAS_ONNX_RUNTIME) { $env:HAS_ONNX_RUNTIME } else { '1' }

function Invoke-Ifw([string]$ExePath, [string[]]$Arguments, [string]$LogFile) {
    Write-Host "suite-cell: running $ExePath $($Arguments -join ' ')"
    $stderrLog = "$LogFile.err"
    $proc = Start-Process -FilePath $ExePath -ArgumentList $Arguments -PassThru `
        -RedirectStandardOutput $LogFile -RedirectStandardError $stderrLog
    $null = $proc.Handle
    if (-not $proc.WaitForExit(15 * 60 * 1000)) {
        try { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue } catch {}
        Fail "$ExePath did not exit within 15 minutes"
    }
    if ($proc.ExitCode -ne 0) {
        if (Test-Path -LiteralPath $LogFile) { Get-Content -LiteralPath $LogFile -Tail 40 | Write-Host }
        if (Test-Path -LiteralPath $stderrLog) { Get-Content -LiteralPath $stderrLog -Tail 40 | Write-Host }
        Fail "$ExePath exited with code $($proc.ExitCode)"
    }
}

function Invoke-BinaryExit([string]$ExePath, [string[]]$Arguments, [int]$ExpectedExit, [string]$Label) {
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $output = (& $ExePath @Arguments 2>&1 | Out-String).Trim()
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevEap
    }
    if ($code -ne $ExpectedExit) {
        Fail "$Label exited with $code (expected $ExpectedExit): $output"
    }
    return $output
}

function Assert-BinaryExit([string]$ExePath, [string[]]$Arguments, [int]$ExpectedExit, [string]$Label) {
    $output = Invoke-BinaryExit $ExePath $Arguments $ExpectedExit $Label
    Write-Host "suite-cell: $Label ok ($output)"
}

try {
    # 1. Silent Qt IFW install into isolated temp root.
    $env:RUNVIL_SKIP_SERVICE_INSTALL = '1'
    Invoke-Ifw $Installer @(
        '--accept-licenses',
        '--default-answer',
        '--confirm-command',
        '--root', $cellRoot,
        'install'
    ) (Join-Path $logs 'install.log')

    # 2. Assert expected binaries, ONNX Runtime bundle, Start Menu shortcuts, and zero speech files.
    $binDir = Join-Path $cellRoot 'bin'
    $expectedBins = @(
        'runvil.exe',
        'terminal-sandbox.exe',
        'rv-workshop.exe',
        'rv-assistant.exe',
        'teachpad.exe'
    )
    foreach ($bin in $expectedBins) {
        $path = Join-Path $binDir $bin
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            Fail "missing installed binary: $path"
        }
        if ((Get-Item -LiteralPath $path).Length -le 0) {
            Fail "installed binary is empty: $path"
        }
    }

    if ($hasOnnxRuntime -eq '1') {
        $runtimeDir = Join-Path $binDir 'runvil-runtime'
        foreach ($rtFile in @('onnxruntime.dll', 'onnxruntime-LICENSE', 'onnxruntime-ThirdPartyNotices.txt')) {
            $rtPath = Join-Path $runtimeDir $rtFile
            if (-not (Test-Path -LiteralPath $rtPath -PathType Leaf)) {
                Fail "missing ONNX Runtime file: $rtPath"
            }
            if ((Get-Item -LiteralPath $rtPath).Length -le 0) {
                Fail "ONNX Runtime file is empty: $rtPath"
            }
        }
    }

    $startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Runvil'
    foreach ($lnk in @('Runvil Workshop.lnk', 'Runvil Assistant.lnk', 'TeachPad.lnk')) {
        $shortcutPath = Join-Path $startMenu $lnk
        if (-not (Test-Path -LiteralPath $shortcutPath -PathType Leaf)) {
            Fail "missing Start Menu shortcut: $shortcutPath"
        }
    }

    $speechDir = Join-Path $profileDir 'speech'
    $speechFiles = @(Get-ChildItem -LiteralPath $speechDir -Recurse -File -ErrorAction SilentlyContinue)
    if ($speechFiles.Count -ne 0) {
        Fail "install must not bundle speech files, found: $($speechFiles.FullName -join ', ')"
    }
    Write-Host "suite-cell: binaries, shortcuts, and empty speech dir verified"

    # 3. Smoke-test installed binaries without opening GUI windows.
    $runvilExe = Join-Path $binDir 'runvil.exe'
    $sandboxExe = Join-Path $binDir 'terminal-sandbox.exe'
    $workshopExe = Join-Path $binDir 'rv-workshop.exe'
    $assistantExe = Join-Path $binDir 'rv-assistant.exe'

    Assert-BinaryExit $runvilExe @('--version') 0 'runvil --version'
    Assert-BinaryExit $sandboxExe @() 125 'terminal-sandbox launch guard'
    Assert-BinaryExit $workshopExe @('--version') 0 'rv-workshop --version'
    Assert-BinaryExit $assistantExe @('--version') 0 'rv-assistant --version'

    # Bare `runvil` (zero args) prints the onboarding card before the daemon starts.
    $env:RUNVIL_RUN_DIR = $runDir
    $stoppedCard = Invoke-BinaryExit $runvilExe @() 0 'runvil onboarding (stopped)'
    if (-not $stoppedCard.Contains('# Runvil ') -or -not $stoppedCard.Contains('## Daemon status') -or -not $stoppedCard.Contains('No local') -or -not $stoppedCard.Contains('### Connect over MCP')) {
        Fail "bare runvil (stopped) onboarding card missing expected sections: $stoppedCard"
    }
    Write-Host "suite-cell: runvil onboarding (stopped) ok"

    # 4. Live upgrade test while `runvil serve` is running from installed bin/.
    $daemonStdout = Join-Path $logs 'daemon.stdout.log'
    $daemonStderr = Join-Path $logs 'daemon.stderr.log'
    $daemonProc = Start-Process -FilePath $runvilExe -ArgumentList @('serve', '--port', '0', '--no-keyring') `
        -PassThru -RedirectStandardOutput $daemonStdout -RedirectStandardError $daemonStderr
    $null = $daemonProc.Handle

    $daemonJson = Join-Path $runDir 'daemon.json'
    $ready = $false
    for ($i = 0; $i -lt 60; $i++) {
        $daemonProc.Refresh()
        if ($daemonProc.HasExited) {
            Fail "runvil serve exited prematurely with $($daemonProc.ExitCode)"
        }
        if (Test-Path -LiteralPath $daemonJson -PathType Leaf) {
            $ready = $true
            break
        }
        Start-Sleep -Milliseconds 500
    }
    if (-not $ready) {
        Fail "runvil serve never wrote $daemonJson within 30 seconds"
    }
    Write-Host "suite-cell: runvil serve is live (pid $($daemonProc.Id))"

    $daemonInfo = Get-Content -LiteralPath $daemonJson -Raw | ConvertFrom-Json
    $daemonPort = [string]$daemonInfo.port
    $daemonToken = [string]$daemonInfo.token
    if (-not $daemonPort -or -not $daemonToken) {
        Fail "daemon.json missing port or token: $daemonJson"
    }
    $liveCard = Invoke-BinaryExit $runvilExe @() 0 'runvil onboarding (running)'
    if (-not $liveCard.Contains("http://127.0.0.1:$daemonPort") -or -not $liveCard.Contains('### Connect over MCP')) {
        Fail "bare runvil (running) onboarding card missing daemon URL http://127.0.0.1:${daemonPort} or MCP section: $liveCard"
    }
    if ($liveCard.Contains($daemonToken)) {
        Fail "bare runvil (running) onboarding card leaked daemon bearer token"
    }
    Write-Host "suite-cell: runvil onboarding (running) ok"

    $downloadDir = Join-Path $httpRoot 'download\v0.0.1-test'
    New-Item -ItemType Directory -Force -Path $downloadDir | Out-Null
    $archiveName = [IO.Path]::GetFileName($CliArchive)
    $servedArchive = Join-Path $downloadDir $archiveName
    Copy-Item -LiteralPath $CliArchive -Destination $servedArchive -Force
    $hash = (Get-FileHash -LiteralPath $servedArchive -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path $downloadDir 'SHA256SUMS'), "$hash  $archiveName`n")

    $portFile = Join-Path $cellTmp 'http-port.txt'
    $serverScript = Join-Path $cellTmp 'serve.py'
    @'
import functools, http.server, pathlib, sys
root, port_file = sys.argv[1], pathlib.Path(sys.argv[2])
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=root)
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
port_file.write_text(str(server.server_address[1]), encoding="utf-8")
server.serve_forever()
'@ | Set-Content -LiteralPath $serverScript -Encoding UTF8

    $pythonCmd = Get-Command python, python3 -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $pythonCmd) { Fail "python is required for local HTTP upgrade test" }
    $httpProc = Start-Process -FilePath $pythonCmd.Source -ArgumentList @($serverScript, $httpRoot, $portFile) `
        -PassThru -RedirectStandardOutput (Join-Path $logs 'http.stdout.log') -RedirectStandardError (Join-Path $logs 'http.stderr.log')
    $null = $httpProc.Handle

    $httpPort = $null
    for ($i = 0; $i -lt 40; $i++) {
        if (Test-Path -LiteralPath $portFile -PathType Leaf) {
            $rawPort = (Get-Content -LiteralPath $portFile -Raw).Trim()
            if ($rawPort -match '^\d+$') {
                $httpPort = $rawPort
                break
            }
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $httpPort) { Fail "local Python HTTP server did not report a port" }

    $env:RUNVIL_RELEASES_BASE_URL = "http://127.0.0.1:$httpPort"
    Write-Host "suite-cell: running live upgrade via install.ps1 from $env:RUNVIL_RELEASES_BASE_URL"
    & $InstallScript -Version 'v0.0.1-test' -InstallDir $binDir -NoModifyPath

    $stopped = $false
    for ($i = 0; $i -lt 20; $i++) {
        $daemonProc.Refresh()
        if ($daemonProc.HasExited) {
            $stopped = $true
            break
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $stopped) {
        Fail "prepare-upgrade did not stop live runvil serve (pid $($daemonProc.Id))"
    }
    if (-not (Test-Path -LiteralPath $runvilExe -PathType Leaf)) { Fail "runvil.exe missing after upgrade" }
    if (-not (Test-Path -LiteralPath $sandboxExe -PathType Leaf)) { Fail "terminal-sandbox.exe missing after upgrade" }
    Assert-BinaryExit $runvilExe @('--version') 0 'upgraded runvil --version'
    Write-Host "suite-cell: live upgrade replaced runvil.exe and terminal-sandbox.exe cleanly"

    # Stop local HTTP server before uninstall.
    try { Stop-Process -Id $httpProc.Id -Force -ErrorAction SilentlyContinue } catch {}
    $httpProc = $null

    # 5. Clean uninstall test while preserving user data sentinel.
    New-Item -ItemType Directory -Force -Path $profileDir | Out-Null
    [IO.File]::WriteAllText($sentinel, $sentinelValue)

    $env:RUNVIL_RUN_DIR = $origRunDir
    $maint = Join-Path $cellRoot 'maintenancetool.exe'
    if (-not (Test-Path -LiteralPath $maint -PathType Leaf)) {
        Fail "missing Qt IFW maintenancetool.exe at $maint"
    }
    Invoke-Ifw $maint @(
        '--accept-licenses',
        '--default-answer',
        '--confirm-command',
        'purge'
    ) (Join-Path $logs 'uninstall.log')

    foreach ($bin in $expectedBins) {
        $path = Join-Path $binDir $bin
        if (Test-Path -LiteralPath $path) {
            Fail "binary survived uninstall purge: $path"
        }
    }
    if (-not (Test-Path -LiteralPath $sentinel -PathType Leaf)) {
        Fail "user sentinel was deleted by uninstall: $sentinel"
    }
    $actualSentinel = [IO.File]::ReadAllText($sentinel)
    if ($actualSentinel -ne $sentinelValue) {
        Fail "user sentinel content changed: got '$actualSentinel'"
    }
    Write-Host "suite-cell: clean uninstall removed binaries and preserved user data"
} finally {
    if ($daemonProc) {
        try {
            $daemonProc.Refresh()
            if (-not $daemonProc.HasExited) { Stop-Process -Id $daemonProc.Id -Force -ErrorAction SilentlyContinue }
        } catch {}
    }
    if ($httpProc) {
        try {
            $httpProc.Refresh()
            if (-not $httpProc.HasExited) { Stop-Process -Id $httpProc.Id -Force -ErrorAction SilentlyContinue }
        } catch {}
    }
    $env:RUNVIL_RUN_DIR = $origRunDir
    $env:RUNVIL_RELEASES_BASE_URL = $origBaseUrl
    $env:RUNVIL_SKIP_SERVICE_INSTALL = $origSkipServiceInstall
    Remove-Item -LiteralPath $sentinel -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $cellTmp -Recurse -Force -ErrorAction SilentlyContinue
}
