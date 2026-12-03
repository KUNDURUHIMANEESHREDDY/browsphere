# Shared cleanup for runners that own a GUID-named TEMP profile.
function Initialize-BrowsphereTestStorage([string]$Profile) {
    [IO.File]::WriteAllText((Join-Path $Profile '.browsphere-disposable-profile'), 'browsphere-test-v1')
    if ($env:BROWSPHERE_STORAGE_RUN_ID -match '^[0-9a-f]{32}$') {
        [IO.File]::WriteAllText((Join-Path $Profile '.browsphere-storage-run'), $env:BROWSPHERE_STORAGE_RUN_ID)
    }
}
function Complete-BrowsphereTestStorage([string]$Profile, $App, [string]$Repo) {
    $savedExit = $global:LASTEXITCODE
    try {
        if ($App -and -not $App.HasExited) {
            try { [void]$App.WaitForExit(5000) } catch {}
            if (-not $App.HasExited) { Write-Warning 'Native process still running; retention deferred'; return }
        }
        # In managed mode the parent owns the lock and cleans its marked profiles.
        if ($env:BROWSPHERE_STORAGE_RUN_ID -match '^[0-9a-f]{32}$') { return }
        & python (Join-Path $Repo 'scripts\maintenance\storage-retention.py') --profile $Profile --apply
        if ($LASTEXITCODE -ne 0) { Write-Warning "Cache retention deferred: $Profile" }
    } catch { Write-Warning "Cache retention deferred: $_" }
    finally { $global:LASTEXITCODE = $savedExit }
}
