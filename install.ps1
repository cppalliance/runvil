param(
    [string]$Version = $(if ($env:RUNVIL_AGENT_VERSION) { $env:RUNVIL_AGENT_VERSION } else { "latest" }),
    [string]$InstallDir = $(if ($env:RUNVIL_INSTALL_DIR) { $env:RUNVIL_INSTALL_DIR } else { [System.IO.Path]::Combine($env:LOCALAPPDATA, "Programs\Runvil\bin") }),
    [string]$Target = $(if ($env:RUNVIL_TARGET) { $env:RUNVIL_TARGET } else { "" }),
    [switch]$NoModifyPath,
    [switch]$Nightly,
    [switch]$Force,
    [switch]$InstallService
)

$OrigErrorActionPreference = $ErrorActionPreference
$OrigProgressPreference = $ProgressPreference
$TempDir = $null

try {
    $ErrorActionPreference = "Stop"
    $ProgressPreference = "SilentlyContinue"

    $UseNightly = $Nightly.IsPresent -or ($env:RUNVIL_NIGHTLY -eq "1")
    $UseForce = $Force.IsPresent -or ($env:RUNVIL_FORCE -eq "1")
    $EffectiveNoModifyPath = $NoModifyPath.IsPresent -or ($env:RUNVIL_NO_MODIFY_PATH -eq "1")
    $EffectiveInstallService = $InstallService.IsPresent -or ($env:RUNVIL_INSTALL_SERVICE -eq "1")
    $SkipServiceUpgrade = ($env:RUNVIL_SKIP_SERVICE_UPGRADE -eq "1")

    if ($InstallDir.Contains(";") -or $InstallDir -match '[\r\n]') {
        throw "Install directory must not contain ';' or newlines: $InstallDir"
    }

    if ($Nightly.IsPresent) {
        $Version = "suite-nightly"
    } elseif ($UseNightly -and -not $PSBoundParameters.ContainsKey("Version") -and ([string]::IsNullOrWhiteSpace($Version) -or $Version -eq "latest")) {
        $Version = "suite-nightly"
    }

    if ([string]::IsNullOrWhiteSpace($Version)) {
        $Version = "latest"
    } elseif ($Version -ne "latest") {
        if ($Version -notmatch '^[A-Za-z0-9._+-]+$' -or $Version.Contains("..")) {
            throw "Invalid version: $Version"
        }
        if ($Version -match '^[0-9]') {
            $Version = "v$Version"
        }
    }

    $ExplicitTarget = -not [string]::IsNullOrWhiteSpace($Target)
    if ($ExplicitTarget) {
        if ($Target -notin @("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc")) {
            throw "Unsupported Windows target: $Target"
        }
    } else {
        $ArchName = $null
        try {
            $ArchName = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        } catch {
            $ArchName = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
        }

        switch -Regex ($ArchName) {
            '^(X64|AMD64)$' { $Target = "x86_64-pc-windows-msvc" }
            '^Arm64$' { $Target = "aarch64-pc-windows-msvc" }
            default { throw "Unsupported Windows architecture: $ArchName" }
        }
    }

    $Repo = "cppalliance/runvil"

    $ReleasesBaseUrl = if ($env:RUNVIL_RELEASES_BASE_URL) {
        $env:RUNVIL_RELEASES_BASE_URL.TrimEnd('/')
    } else {
        "https://github.com/$Repo/releases"
    }

    if ($ReleasesBaseUrl -notmatch '^(https://|http://(127\.0\.0\.1|localhost)(:|/|$))') {
        throw "Unsupported releases base URL (HTTPS required): $ReleasesBaseUrl"
    }

    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    } catch {}

    function Resolve-LatestTag {
        param([string]$LatestUrl)
        foreach ($method in @("HEAD", "GET")) {
            for ($attempt = 1; $attempt -le 3; $attempt++) {
                $resp = $null
                try {
                    $req = [System.Net.HttpWebRequest]::Create($LatestUrl)
                    $req.Method = $method
                    $req.AllowAutoRedirect = $false
                    $resp = $req.GetResponse()
                    $loc = $resp.Headers["Location"]
                    if ($loc -and $loc -match '/tag/([^/?#]+)') {
                        $tag = $Matches[1]
                        if ($tag -match '^[A-Za-z0-9._+-]+$' -and -not $tag.Contains("..")) {
                            return $tag
                        }
                    }
                    break
                } catch [System.Net.WebException] {
                    $httpResp = $_.Exception.Response
                    if ($httpResp) {
                        try {
                            $code = [int]$httpResp.StatusCode
                            $loc = $httpResp.Headers["Location"]
                            if ($loc -and $loc -match '/tag/([^/?#]+)') {
                                $tag = $Matches[1]
                                if ($tag -match '^[A-Za-z0-9._+-]+$' -and -not $tag.Contains("..")) {
                                    return $tag
                                }
                            }
                            if ($code -eq 405 -and $method -eq "HEAD") {
                                break
                            }
                        } finally {
                            $httpResp.Dispose()
                        }
                    }
                    if ($attempt -eq 3) {
                        break
                    }
                    Start-Sleep -Seconds 2
                } catch {
                    if ($attempt -eq 3) {
                        break
                    }
                    Start-Sleep -Seconds 2
                } finally {
                    if ($resp) {
                        $resp.Dispose()
                    }
                }
            }
        }
        return $null
    }

    if ($Version -eq "latest") {
        $ResolvedTag = Resolve-LatestTag -LatestUrl "$ReleasesBaseUrl/latest"
        if ($ResolvedTag -and ($ResolvedTag -match '^v[0-9]')) {
            $Version = $ResolvedTag
        } elseif ($ResolvedTag) {
            Write-Host "Latest release tag '$ResolvedTag' is not a Runvil Suite release (vX.Y.Z); falling back to suite-nightly."
            $Version = "suite-nightly"
        } else {
            Write-Host "Could not resolve a vX.Y.Z latest release tag; falling back to suite-nightly."
            $Version = "suite-nightly"
        }
    }
    $BaseUrl = "$ReleasesBaseUrl/download/$Version"

    function Invoke-Download {
        param(
            [string]$Uri,
            [string]$OutFile
        )
        for ($attempt = 1; $attempt -le 3; $attempt++) {
            try {
                Invoke-WebRequest -Uri $Uri -OutFile $OutFile -UseBasicParsing
                return
            } catch {
                if ($attempt -eq 3) {
                    throw
                }
                Start-Sleep -Seconds 2
            }
        }
    }

    function Move-FileIntoPlace {
        param(
            [string]$SourceFile,
            [string]$TargetFile
        )
        $DestDir = [System.IO.Path]::GetDirectoryName($TargetFile)
        $FileName = [System.IO.Path]::GetFileName($TargetFile)
        if (Test-Path -LiteralPath $TargetFile -PathType Container) {
            throw "Install destination is a directory: $TargetFile"
        }
        if (Test-Path -LiteralPath $TargetFile) {
            $TargetAttrs = [System.IO.File]::GetAttributes($TargetFile)
            if ($TargetAttrs -band [System.IO.FileAttributes]::ReparsePoint) {
                throw "Refusing to overwrite a linked file at $TargetFile"
            }
        }
        $StagedFile = [System.IO.Path]::Combine($DestDir, "." + $FileName + "." + [System.Guid]::NewGuid().ToString("N") + ".tmp")
        try {
            [System.IO.File]::Copy($SourceFile, $StagedFile, $true)
            try {
                Move-Item -LiteralPath $StagedFile -Destination $TargetFile -Force
            } catch {
                $InnerEx = if ($_.ErrorRecord -and $_.ErrorRecord.Exception) { $_.ErrorRecord.Exception } else { $_.Exception }
                $IsLocked = ($InnerEx -is [System.IO.IOException]) -or ($InnerEx -is [System.UnauthorizedAccessException])
                if (-not $IsLocked -or -not (Test-Path -LiteralPath $TargetFile -PathType Leaf)) {
                    throw
                }
                $OldFile = "$TargetFile." + [System.Guid]::NewGuid().ToString("N") + ".old"
                Move-Item -LiteralPath $TargetFile -Destination $OldFile -Force
                try {
                    Move-Item -LiteralPath $StagedFile -Destination $TargetFile -Force
                } catch {
                    Move-Item -LiteralPath $OldFile -Destination $TargetFile -Force -ErrorAction SilentlyContinue
                    throw
                }
                Remove-Item -LiteralPath $OldFile -Force -ErrorAction SilentlyContinue
            }
        } finally {
            if (Test-Path -LiteralPath $StagedFile -PathType Leaf) {
                Remove-Item -LiteralPath $StagedFile -Force -ErrorAction SilentlyContinue
            }
        }
    }

    function Install-StageDirectory {
        param(
            [string]$SourceDir,
            [string]$DestDir,
            [string]$DeferFileName = ""
        )
        if (Test-Path -LiteralPath $DestDir -PathType Leaf) {
            throw "Install destination is a file where a directory is expected: $DestDir"
        }
        $DestInfo = [System.IO.Directory]::CreateDirectory($DestDir)
        if ($DestInfo.Attributes -band [System.IO.FileAttributes]::ReparsePoint) {
            throw "Refusing to install into a linked directory at $DestDir"
        }

        $SrcInfo = New-Object System.IO.DirectoryInfo($SourceDir)
        foreach ($SubDir in $SrcInfo.GetDirectories()) {
            $TargetSubDir = [System.IO.Path]::Combine($DestDir, $SubDir.Name)
            Install-StageDirectory -SourceDir $SubDir.FullName -DestDir $TargetSubDir
        }

        $DeferredSrc = $null
        foreach ($SrcFile in $SrcInfo.GetFiles()) {
            if ($DeferFileName -and ($SrcFile.Name -ieq $DeferFileName)) {
                $DeferredSrc = $SrcFile
                continue
            }
            $TargetFile = [System.IO.Path]::Combine($DestDir, $SrcFile.Name)
            Move-FileIntoPlace -SourceFile $SrcFile.FullName -TargetFile $TargetFile
        }

        if ($DeferredSrc) {
            $TargetFile = [System.IO.Path]::Combine($DestDir, $DeferredSrc.Name)
            Move-FileIntoPlace -SourceFile $DeferredSrc.FullName -TargetFile $TargetFile
        }
    }

    $TempDir = [System.IO.Path]::Combine([System.IO.Path]::GetTempPath(), "runvil-agent-install-" + [System.Guid]::NewGuid().ToString("N"))
    [void][System.IO.Directory]::CreateDirectory($TempDir)

    $MaxPairAttempts = if ($Version -eq "suite-nightly") { 3 } else { 1 }
    for ($pairAttempt = 1; $pairAttempt -le $MaxPairAttempts; $pairAttempt++) {
        $SumsPath = [System.IO.Path]::Combine($TempDir, "SHA256SUMS")
        Invoke-Download -Uri "$BaseUrl/SHA256SUMS" -OutFile $SumsPath
        $SumsLines = Get-Content -LiteralPath $SumsPath

        $Archive = "runvil-$Target.zip"
        $ExpectedLine = $SumsLines | Where-Object { $_ -match ("\s+\*?" + [regex]::Escape($Archive) + "$") } | Select-Object -First 1
        if (-not $ExpectedLine -and -not $ExplicitTarget -and $Target -eq "aarch64-pc-windows-msvc") {
            $FallbackArchive = "runvil-x86_64-pc-windows-msvc.zip"
            $FallbackLine = $SumsLines | Where-Object { $_ -match ("\s+\*?" + [regex]::Escape($FallbackArchive) + "$") } | Select-Object -First 1
            if ($FallbackLine) {
                Write-Host "No ARM64 archive in SHA256SUMS; falling back to $FallbackArchive."
                $Archive = $FallbackArchive
                $ExpectedLine = $FallbackLine
            }
        }
        if (-not $ExpectedLine) {
            throw "SHA256SUMS does not contain an entry for $Archive"
        }

        $ArchivePath = [System.IO.Path]::Combine($TempDir, $Archive)
        Write-Host "Downloading $Archive from $BaseUrl..."
        Invoke-Download -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath

        $ExpectedHash = ($ExpectedLine -split '\s+')[0].ToLowerInvariant()
        $ActualHash = (Get-FileHash -LiteralPath $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($ActualHash -eq $ExpectedHash) {
            break
        }
        if ($pairAttempt -eq $MaxPairAttempts) {
            throw "Checksum mismatch for ${Archive}: expected $ExpectedHash, got $ActualHash"
        }
    }

    $StageDir = [System.IO.Path]::Combine($TempDir, "stage")
    [void][System.IO.Directory]::CreateDirectory($StageDir)
    Expand-Archive -LiteralPath $ArchivePath -DestinationPath $StageDir -Force

    $StagedRunvil = [System.IO.Path]::Combine($StageDir, "runvil.exe")
    if (-not (Test-Path -LiteralPath $StagedRunvil -PathType Leaf)) {
        throw "Archive did not contain runvil.exe"
    }

    $PrevEAP = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $StagedRunvil --help *> $null
        $HelpExit = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $PrevEAP
    }
    if ($HelpExit -ne 0) {
        throw "Downloaded binary cannot execute on this system (exit code $HelpExit)"
    }

    $InstallDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($InstallDir)
    if ($InstallDir.Contains(";") -or $InstallDir -match '[\r\n]') {
        throw "Install directory must not contain ';' or newlines: $InstallDir"
    }

    $TrimmedRawDir = $InstallDir.TrimEnd('\', '/')
    $RawLeaf = [System.IO.Path]::GetFileName($TrimmedRawDir)
    $RawParent = [System.IO.Path]::GetDirectoryName($TrimmedRawDir)
    $RawProgramRoot = if ($RawLeaf -ieq "bin" -and -not [string]::IsNullOrEmpty($RawParent)) { $RawParent } else { $TrimmedRawDir }
    $ExistingInstall =
        (Test-Path -LiteralPath ([System.IO.Path]::Combine($TrimmedRawDir, "runvil.exe")) -PathType Leaf) -or
        (Test-Path -LiteralPath ([System.IO.Path]::Combine($RawProgramRoot, "bin", "runvil.exe")) -PathType Leaf) -or
        (Test-Path -LiteralPath ([System.IO.Path]::Combine($RawProgramRoot, "maintenancetool.exe")) -PathType Leaf)

    if (Test-Path -LiteralPath $InstallDir -PathType Leaf) {
        throw "Install directory path is an existing file: $InstallDir"
    }
    $InstallDirInfo = [System.IO.Directory]::CreateDirectory($InstallDir)
    if ($InstallDirInfo.Attributes -band [System.IO.FileAttributes]::ReparsePoint) {
        throw "Refusing to install into a linked directory at $InstallDir"
    }
    $InstallDir = (Resolve-Path -LiteralPath $InstallDir).ProviderPath
    if ($InstallDir.Contains(";") -or $InstallDir -match '[\r\n]') {
        throw "Install directory must not contain ';' or newlines: $InstallDir"
    }

    $TrimmedInstallDir = $InstallDir.TrimEnd('\', '/')
    $LeafName = [System.IO.Path]::GetFileName($TrimmedInstallDir)
    $ParentDir = [System.IO.Path]::GetDirectoryName($TrimmedInstallDir)
    $ProgramRoot = if ($LeafName -ieq "bin" -and -not [string]::IsNullOrEmpty($ParentDir)) { $ParentDir } else { $TrimmedInstallDir }

    $DestExe = [System.IO.Path]::Combine($InstallDir, "runvil.exe")
    if (Test-Path -LiteralPath $DestExe -PathType Container) {
        throw "Install destination is a directory: $DestExe"
    }

    $StateFile = [System.IO.Path]::Combine($TempDir, "upgrade-state.json")
    $RanPrepareUpgrade = $false
    if ($ExistingInstall -and -not $SkipServiceUpgrade) {
        $PrepareArgs = @("service", "prepare-upgrade", "--install-dir", $ProgramRoot, "--state-file", $StateFile)
        if ($UseForce) {
            $PrepareArgs += "--force"
        }
        $PrevEAP = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        try {
            & $StagedRunvil @PrepareArgs
            $PrepareExit = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $PrevEAP
        }
        if ($PrepareExit -eq 3) {
            throw "Runvil daemon has active job(s). Wait for them to finish or re-run with -Force (or RUNVIL_FORCE=1)."
        } elseif ($PrepareExit -eq 4) {
            throw "Runvil desktop apps are running under $ProgramRoot. Close them or re-run with -Force (or RUNVIL_FORCE=1)."
        } elseif ($PrepareExit -ne 0) {
            throw "runvil service prepare-upgrade failed with exit code $PrepareExit"
        }
        $RanPrepareUpgrade = $true
    }

    Install-StageDirectory -SourceDir $StageDir -DestDir $InstallDir -DeferFileName "runvil.exe"

    if (-not (Test-Path -LiteralPath $DestExe -PathType Leaf)) {
        throw "Failed to install executable at $DestExe"
    }

    if ($RanPrepareUpgrade -and (Test-Path -LiteralPath $StateFile -PathType Leaf)) {
        $PrevEAP = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        try {
            & $DestExe service finish-upgrade --state-file $StateFile
            $FinishExit = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $PrevEAP
        }
        if ($FinishExit -ne 0) {
            throw "runvil service finish-upgrade failed with exit code $FinishExit"
        }
    }

    if (-not $RanPrepareUpgrade -and $EffectiveInstallService) {
        $PrevEAP = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        try {
            & $DestExe service install
            $ServiceInstallExit = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $PrevEAP
        }
        if ($ServiceInstallExit -ne 0) {
            throw "runvil service install failed with exit code $ServiceInstallExit"
        }
    }

    if (-not $EffectiveNoModifyPath) {
        $NormalizedInstallDir = $InstallDir.TrimEnd('\')
        $RegKey = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Environment", $true)
        try {
            $HasPath = $RegKey.GetValueNames() -contains "Path"
            $RawUserPath = if ($HasPath) {
                [string]$RegKey.GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            } else {
                ""
            }
            $ValueKind = if ($HasPath) {
                $RegKey.GetValueKind("Path")
            } else {
                [Microsoft.Win32.RegistryValueKind]::ExpandString
            }
            $PathParts = @(if ($RawUserPath) { $RawUserPath -split ';' | Where-Object { $_ -ne '' } })
            $ExpandedUserParts = @($PathParts | ForEach-Object {
                [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\')
            })
            if ($ExpandedUserParts -notcontains $NormalizedInstallDir) {
                $NewPath = (@($InstallDir) + @($PathParts)) -join ';'
                $RegKey.SetValue("Path", $NewPath, $ValueKind)
                try {
                    if (-not ("RunvilNativeMethods" -as [type])) {
                        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class RunvilNativeMethods {
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageTimeout(
        IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam,
        uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);
}
"@
                    }
                    $broadcastResult = [UIntPtr]::Zero
                    [void][RunvilNativeMethods]::SendMessageTimeout(
                        [IntPtr]0xffff, 0x001A, [UIntPtr]::Zero, "Environment", 0x0002, 5000, [ref]$broadcastResult
                    )
                } catch {}
                Write-Host "Added $InstallDir to your User PATH."
            }
        } finally {
            if ($RegKey) {
                $RegKey.Dispose()
            }
        }
        $SessionRaw = @(if ($env:Path) { $env:Path -split ';' | Where-Object { $_ -ne '' } })
        $NormalizedSessionParts = @($SessionRaw | ForEach-Object { $_.TrimEnd('\') })
        if ($NormalizedSessionParts -notcontains $NormalizedInstallDir) {
            $env:Path = (@($InstallDir) + @($SessionRaw)) -join ';'
        }
    }

    Write-Host "Installed runvil.exe to $DestExe"

    if (-not $EffectiveNoModifyPath) {
        try {
            $ShadowPath = $null
            $MachinePath = [Environment]::GetEnvironmentVariable("Path", "Machine")
            $EffectiveUserPath = [Environment]::GetEnvironmentVariable("Path", "User")
            $PersistentDirs = @(
                if ($MachinePath) { $MachinePath -split ';' | Where-Object { $_ -ne '' } }
                if ($EffectiveUserPath) { $EffectiveUserPath -split ';' | Where-Object { $_ -ne '' } }
            )
            foreach ($Entry in $PersistentDirs) {
                try {
                    $Trimmed = $Entry.Trim()
                    if (-not $Trimmed) { continue }
                    $Candidate = [System.IO.Path]::Combine($Trimmed, "runvil.exe")
                    if (Test-Path -LiteralPath $Candidate -PathType Leaf) {
                        $ResolvedCandidate = (Resolve-Path -LiteralPath $Candidate).ProviderPath
                        if ($ResolvedCandidate -ine $DestExe) {
                            $ShadowPath = $ResolvedCandidate
                        }
                        break
                    }
                } catch {
                    continue
                }
            }
            if (-not $ShadowPath) {
                $ExistingCmd = Get-Command runvil -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
                if ($ExistingCmd -and $ExistingCmd.Source) {
                    $ResolvedCmd = (Resolve-Path -LiteralPath $ExistingCmd.Source).ProviderPath
                    if ($ResolvedCmd -ine $DestExe) {
                        $ShadowPath = $ResolvedCmd
                    }
                }
            }
            if ($ShadowPath) {
                Write-Warning "'runvil' in your PATH resolves to $ShadowPath, which shadows $DestExe. Remove or update $ShadowPath, or place $InstallDir earlier in your PATH."
            }
        } catch {}
    }

    Write-Host "Run 'runvil' to see connection status and MCP setup, or 'runvil login' to configure API keys."
} finally {
    if ($TempDir) {
        Remove-Item -LiteralPath $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
    $ErrorActionPreference = $OrigErrorActionPreference
    $ProgressPreference = $OrigProgressPreference
}
