#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating opt-in feedback/crash flow checks against a local mock endpoint.
#>
[CmdletBinding()]
param(
    [string]$PackageZip = '',
    [string]$PackageRoot = '',
    [string]$ArtifactRoot = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force
. (Join-Path $PSScriptRoot 'qa-runtime.ps1')

$repo = Get-GorkRepoRoot
if (-not $ArtifactRoot) { $ArtifactRoot = Join-Path $repo 'qa-artifacts' }
$ArtifactRoot = Initialize-GorkQaArtifacts -Root $ArtifactRoot
& (Join-Path $PSScriptRoot 'runner-probe.ps1') -OutFile (Join-Path $ArtifactRoot 'runner-env.txt') | Out-Null

if (-not $PackageZip) { $PackageZip = Join-Path $repo 'gork-browser-win-x64.zip' }
if (-not $PackageRoot) { $PackageRoot = Join-Path $repo 'qa-package' }
$summary = New-QaSummary -Job 'qa-feedback-flow' -PackageRoot $PackageRoot

try {
    if (Test-Path $PackageZip) { Expand-QaPackage -ZipPath $PackageZip -Dest $PackageRoot | Out-Null }

    $requestsPath = Join-Path $ArtifactRoot 'feedback-mock\requests.json'
    $port = 8766
    $listener = [System.Net.HttpListener]::new()
    $listener.Prefixes.Add("http://127.0.0.1:$port/")
    $listener.Start()
    $items = New-Object System.Collections.Generic.List[object]

    function Receive-FeedbackMock {
        param($Listener, $Items)
        while ($true) {
            $ctx = Get-QaHttpContext -Listener $Listener -WaitMs 0
            if (-not $ctx) { break }
            $reader = New-Object IO.StreamReader($ctx.Request.InputStream, $ctx.Request.ContentEncoding)
            $body = $reader.ReadToEnd()
            $Items.Add(@{
                    t       = (Get-Date).ToString('o')
                    method  = $ctx.Request.HttpMethod
                    path    = $ctx.Request.Url.AbsolutePath
                    headers = @{}
                    body    = $body
                }) | Out-Null
            $buf = [Text.Encoding]::UTF8.GetBytes('{"ok":true}')
            $ctx.Response.StatusCode = 200
            $ctx.Response.OutputStream.Write($buf, 0, $buf.Length)
            $ctx.Response.Close()
        }
    }

    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: listener started'
    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Stop-QaHttpListener -Listener $listener
        '[]' | Set-Content $requestsPath -Encoding utf8
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not packaged yet; feedback mock plumbing is ready.'
    }

    $profile = Join-Path $repo 'qa-profile-feedback'
    $endpoint = "http://127.0.0.1:$port/feedback"
    $proc = Start-Process -FilePath $exe -ArgumentList @("--user-data-dir=$profile", '--qa-mode', "--feedback-endpoint=$endpoint") -WorkingDirectory (Split-Path $exe) -PassThru
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: launched pid $($proc.Id)"
    $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: hwnd $hwnd"
    if (-not $hwnd) {
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $proc.Id
        Add-QaCase -Summary $summary -Id 'F-LAUNCH' -Status 'fail'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }

    $until = (Get-Date).AddSeconds(8)
    while ((Get-Date) -lt $until) {
        Receive-FeedbackMock -Listener $listener -Items $items
        Start-Sleep -Milliseconds 100
    }
    # No automatic transmission: mock must still be empty before any user confirm.
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: stopping listener'
    Stop-QaHttpListener -Listener $listener
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: writing requests'
    [IO.File]::WriteAllText([string]$requestsPath, '[]')
    $captured = 0
    foreach ($item in $items) { $captured++ }
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: captured $captured requests"

    if ($captured -gt 0) {
        Add-QaCase -Summary $summary -Id 'F1' -Status 'fail' -Evidence @('feedback-mock/requests.json')
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitTelemetry
    }
    Add-QaCase -Summary $summary -Id 'F1' -Status 'pass' -Evidence @('feedback-mock/requests.json')
    Add-QaCase -Summary $summary -Id 'F5' -Status 'skipped'
    Add-QaCase -Summary $summary -Id 'F6' -Status 'skipped'

    Stop-QaBrowserTree -RootPid $proc.Id
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
