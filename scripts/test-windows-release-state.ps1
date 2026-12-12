$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'windows-release-state.ps1')
$version = '1.2.3'
$assets = @('Setup-x64.exe', 'Setup-x64.exe.sha256', 'manifest.json', 'verification.json') |
    ForEach-Object { @{ name = "Shard-$version-$_"; size = 123 } }

foreach ($case in @(
    @{ release = $null; action = 'publish-draft' },
    @{ release = @{ isDraft = $true; assets = $assets }; action = 'publish-draft' },
    @{ release = @{ isDraft = $true; assets = @($assets[0]) }; action = 'publish-draft' },
    @{ release = @{ isDraft = $false; assets = $assets }; action = 'skip-complete' },
    @{ release = @{ isDraft = $false; assets = @() }; action = 'upload-missing' },
    @{ release = @{ isDraft = $false; assets = @(@{ name = 'source.zip'; size = 123 }) }; action = 'upload-missing' }
)) {
    if ((Get-WindowsReleaseAction $case.release $version) -ne $case.action) {
        throw "Incorrect action for $($case | ConvertTo-Json -Depth 5 -Compress)"
    }
}
foreach ($release in @(
    @{ isDraft = $false; assets = @($assets[0]) },
    @{ isDraft = $false; isPrerelease = $true; assets = $assets },
    @{ isDraft = $false; assets = @($assets[0], $assets[1], $assets[2], @{ name = "Shard-$version-verification.json"; size = 0 }) }
)) {
    $rejected = $false
    try { Get-WindowsReleaseAction $release $version | Out-Null } catch { $rejected = $true }
    if (-not $rejected) { throw 'Accepted an incomplete published Windows package or a prerelease' }
}
Write-Host 'Windows release state checks passed (9 cases)'
