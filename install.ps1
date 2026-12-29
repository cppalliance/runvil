param(
    [string]$Version = $(if ($env:RUNVIL_AGENT_VERSION) { $env:RUNVIL_AGENT_VERSION } else { "latest" }),
    [string]$InstallDir = $(if ($env:RUNVIL_INSTALL_DIR) { $env:RUNVIL_INSTALL_DIR } else { [System.IO.Path]::Combine($env:LOCALAPPDATA, "Runvil\bin") }),
    [string]$Target = $(if ($env:RUNVIL_TARGET) { $env:RUNVIL_TARGET } else { "" }),
    [switch]$NoModifyPath
)

$OrigErrorActionPreference = $ErrorActionPreference
$OrigProgressPreference = $ProgressPreference
$TempDir = $null
$StagedExe = $null

try {
    $ErrorActionPreference = "Stop"
    $ProgressPreference = "SilentlyContinue"

    if ($InstallDir.Contains(";") -or $InstallDir -match '[\r\n]') {
        throw "Install directory must not contain ';' or newlines: $InstallDir"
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

    $Repo = "cppalliance/runvil-agent"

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

    $UnresolvedLatest = $false
    if ($Version -eq "latest") {
        $ResolvedTag = Resolve-LatestTag -LatestUrl "$ReleasesBaseUrl/latest"
        if ($ResolvedTag) {
            $Version = $ResolvedTag
            $BaseUrl = "$ReleasesBaseUrl/download/$Version"
        } else {
            $UnresolvedLatest = $true
            $BaseUrl = "$ReleasesBaseUrl/latest/download"
        }
    } else {
        $BaseUrl = "$ReleasesBaseUrl/download/$Version"
    }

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

    $TempDir = [System.IO.Path]::Combine([System.IO.Path]::GetTempPath(), "runvil-agent-install-" + [System.Guid]::NewGuid().ToString("N"))
    [void][System.IO.Directory]::CreateDirectory($TempDir)

    $MaxPairAttempts = if ($UnresolvedLatest) { 3 } else { 1 }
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

    Expand-Archive -LiteralPath $ArchivePath -DestinationPath $TempDir -Force
    $InstallDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($InstallDir)
    if ($InstallDir.Contains(";") -or $InstallDir -match '[\r\n]') {
        throw "Install directory must not contain ';' or newlines: $InstallDir"
    }
    [void][System.IO.Directory]::CreateDirectory($InstallDir)
    $InstallDir = (Resolve-Path -LiteralPath $InstallDir).ProviderPath
    if ($InstallDir.Contains(";") -or $InstallDir -match '[\r\n]') {
        throw "Install directory must not contain ';' or newlines: $InstallDir"
    }
    $DestExe = [System.IO.Path]::Combine($InstallDir, "runvil.exe")
    if (Test-Path -LiteralPath $DestExe -PathType Container) {
        throw "Install destination is a directory: $DestExe"
    }

    $ExtractedExe = [System.IO.Path]::Combine($TempDir, "runvil.exe")
    $StagedExe = [System.IO.Path]::Combine($InstallDir, ".runvil-" + [System.Guid]::NewGuid().ToString("N") + ".exe")
    Copy-Item -LiteralPath $ExtractedExe -Destination $StagedExe -Force
    & $StagedExe --help *> $null
    if ($LASTEXITCODE -ne 0) {
        throw "Downloaded binary cannot execute on this system (exit code $LASTEXITCODE)"
    }
    # Older releases and lexical-only targets have no CPU runtime.
    $RuntimeSource = [System.IO.Path]::Combine($TempDir, "runvil-runtime")
    if (Test-Path -LiteralPath $RuntimeSource -PathType Container) {
        $RuntimeDir = [System.IO.Path]::Combine($InstallDir, "runvil-runtime")
        $RuntimeInfo = [System.IO.Directory]::CreateDirectory($RuntimeDir)
        if ($RuntimeInfo.Attributes -band [System.IO.FileAttributes]::ReparsePoint) {
            throw "Refusing to install into a linked runtime directory at $RuntimeDir"
        }
        foreach ($File in "onnxruntime-LICENSE", "onnxruntime-ThirdPartyNotices.txt", "onnxruntime.dll") {
            $Destination = [System.IO.Path]::Combine($RuntimeDir, $File)
            if (Test-Path -LiteralPath $Destination -PathType Container) {
                throw "Install destination is a directory at $Destination"
            }
            $StagedFile = [System.IO.Path]::Combine($RuntimeDir, [System.IO.Path]::GetRandomFileName())
            try {
                [System.IO.File]::Copy([System.IO.Path]::Combine($RuntimeSource, $File), $StagedFile)
                Move-Item -LiteralPath $StagedFile -Destination $Destination -Force
            } finally {
                Remove-Item -LiteralPath $StagedFile -Force -ErrorAction SilentlyContinue
            }
        }
    }
    Move-Item -LiteralPath $StagedExe -Destination $DestExe -Force
    $StagedExe = $null

    if (-not (Test-Path -LiteralPath $DestExe -PathType Leaf)) {
        throw "Failed to install executable at $DestExe"
    }

    if (-not $NoModifyPath) {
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

    if (-not $NoModifyPath) {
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
} finally {
    if ($StagedExe) {
        Remove-Item -LiteralPath $StagedExe -Force -ErrorAction SilentlyContinue
    }
    if ($TempDir) {
        Remove-Item -LiteralPath $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
    $ErrorActionPreference = $OrigErrorActionPreference
    $ProgressPreference = $OrigProgressPreference
}
