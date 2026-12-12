# Return the permitted next action without changing an existing release.
function Get-WindowsReleaseAction($Release, [string]$Version) {
    if (-not $Release -or $Release.isDraft) { return 'publish-draft' }
    if ($Release.isPrerelease) { throw 'The existing release is a prerelease; use a new stable version tag' }
    $required = @(
        "Shard-$Version-Setup-x64.exe",
        "Shard-$Version-Setup-x64.exe.sha256",
        "Shard-$Version-manifest.json",
        "Shard-$Version-verification.json"
    )
    $assets = @($Release.assets)
    $present = @($assets | Where-Object { $_.name -in $required })
    if ($present.Count -eq $required.Count -and @($present | Where-Object { $_.size -le 0 }).Count -eq 0) { return 'skip-complete' }
    if ($present.Count -eq 0) { return 'upload-missing' }
    throw 'The published release has a partial Windows package. Use a new version tag; existing published assets will not be replaced.'
}
