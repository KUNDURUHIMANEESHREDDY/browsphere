param([switch]$SkipAppBuild)
$ErrorActionPreference = 'Stop'
$repo = $PSScriptRoot
$payload = Join-Path $repo 'src-tauri\bundled-ai'
# Tev1's upstream fine-tuned weights do not yet have a finalized redistribution
# license. Keep local experimental downloads isolated from public releases.
if (Test-Path (Join-Path $payload 'models\manifests\registry.ollama.ai\library\tev1\0.8b')) {
    throw 'Tev1 weights redistribution license is unresolved: public offline package blocked until explicit licensing is verified.'
}
$dest = Join-Path $repo 'dist\Browsphere-Offline'
if (-not (Test-Path (Join-Path $payload 'runtime\ollama.exe'))) { throw 'Run prepare-bundled-runtime.ps1 first' }
if (-not (Test-Path (Join-Path $payload 'models\LFM3-VL-LICENSE.txt'))) { throw 'Run prepare-bundled-model.ps1 first' }
$files = @(Get-ChildItem -LiteralPath $payload -Recurse -File | Sort-Object FullName)
$relative = @($files | ForEach-Object { $_.FullName.Substring($payload.Length+1) })
if ($relative.Count -lt 40 -or @($relative | Where-Object { $_ -match '["$]' }).Count -gt 0) { throw 'Invalid payload' }
$hooks = [System.Collections.Generic.List[string]]::new()
$hooks.Add('!macro NSIS_HOOK_PREINSTALL')
foreach ($file in $relative) {
    $hooks.Add('  IfFileExists "$EXEDIR\bundled-ai\'+$file+'" +3 0')
    $hooks.Add('  MessageBox MB_ICONSTOP "Missing offline payload. Keep bundled-ai beside setup."')
    $hooks.Add('  Abort')
}
$hooks.Add('!macroend')
$hooks.Add('!macro NSIS_HOOK_POSTINSTALL')
foreach ($file in $relative) {
    $parent = Split-Path $file -Parent
    $target = '$INSTDIR\bundled-ai'
    if ($parent) { $target += '\'+$parent }
    $hooks.Add('  CreateDirectory "'+$target+'"')
    $hooks.Add('  ClearErrors')
    $hooks.Add('  CopyFiles /SILENT "$EXEDIR\bundled-ai\'+$file+'" "'+$target+'"')
    $hooks.Add('  IfErrors 0 +3')
    $hooks.Add('  MessageBox MB_ICONSTOP "Offline model copy failed. Check available disk space."')
    $hooks.Add('  Abort')
}
$hooks.Add('!macroend')
$hooks.Add('!macro NSIS_HOOK_PREUNINSTALL')
foreach ($file in $relative) { $hooks.Add('  Delete "$INSTDIR\bundled-ai\'+$file+'"') }
$dirs = @($relative | ForEach-Object { $p=Split-Path $_ -Parent; while($p) { $p; $p=Split-Path $p -Parent } } | Sort-Object -Unique | Sort-Object Length -Descending)
$hooks.Add('  RMDir "$INSTDIR\bundled-ai\models\manifests-v2"')
foreach ($dir in $dirs) { $hooks.Add('  RMDir "$INSTDIR\bundled-ai\'+$dir+'"') }
$hooks.Add('  RMDir "$INSTDIR\bundled-ai"')
$hooks.Add('!macroend')
$hookPath = Join-Path $payload 'installer-hooks.nsh'
# Store hooks outside the copied payload, so repeated builds do not package generated hooks.
$hookPath = Join-Path $repo 'src-tauri\offline-installer-hooks.nsh'
$hooks | Set-Content -LiteralPath $hookPath -Encoding ASCII
Push-Location (Join-Path $repo 'src-tauri')
try {
    if (-not $SkipAppBuild) {
        cargo tauri build --no-bundle --ci
        if ($LASTEXITCODE -ne 0) { throw 'App build failed' }
    }
    cargo tauri bundle --bundles nsis --config tauri.bundled-model.conf.json --ci
    if ($LASTEXITCODE -ne 0) { throw 'Offline installer build failed' }
} finally { Pop-Location }
$installer = Get-ChildItem (Join-Path $repo 'target\release\bundle\nsis') -File | Where-Object Name -match '^Browsphere[ _-]Offline.*setup\.exe$' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $installer) { throw 'Offline installer not found' }
New-Item -ItemType Directory -Path $dest -Force | Out-Null
Copy-Item -LiteralPath $installer.FullName -Destination (Join-Path $dest 'Browsphere-Offline-setup.exe') -Force
$destPayload=Join-Path $dest 'bundled-ai'
New-Item -ItemType Directory -Path $destPayload -Force | Out-Null
foreach ($file in $relative) {
    $source=Join-Path $payload $file
    $target=Join-Path $destPayload $file
    New-Item -ItemType Directory -Path (Split-Path $target) -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination $target -Force
    if ((Get-FileHash $source).Hash -ne (Get-FileHash $target).Hash) { throw "Payload copy failed: $file" }
}
# The distribution may contain a previous build's SHA256SUMS.txt.
# Rebuild the manifest from the freshly copied setup and every bundled file.
$distributionFiles = @(
    Get-Item -LiteralPath (Join-Path $dest 'Browsphere-Offline-setup.exe')
) + @(Get-ChildItem -LiteralPath $destPayload -Recurse -File | Sort-Object FullName)
$manifestLines = foreach ($item in $distributionFiles) {
    $relativePath = $item.FullName.Substring($dest.Length + 1).Replace('\', '/')
    '{0}  {1}' -f (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $relativePath
}
$manifestPath = Join-Path $dest 'SHA256SUMS.txt'
$manifestTemp = Join-Path $dest 'SHA256SUMS.txt.tmp'
[System.IO.File]::WriteAllLines($manifestTemp, [string[]]$manifestLines, [System.Text.UTF8Encoding]::new($false))
Move-Item -LiteralPath $manifestTemp -Destination $manifestPath -Force
# Fail the build if checksums are missing, stale, or do not round-trip.
$verified = 0
foreach ($entry in (Get-Content -LiteralPath $manifestPath -Encoding UTF8)) {
    if ($entry -notmatch '^([0-9a-f]{64})  (.+)$') { throw 'Malformed offline distribution checksum manifest' }
    $expectedHash, $relativePath = $Matches[1], $Matches[2]
    $filePath = Join-Path $dest $relativePath.Replace('/', '\')
    if (-not (Test-Path -LiteralPath $filePath -PathType Leaf) -or
        (Get-FileHash -LiteralPath $filePath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expectedHash) {
        throw "Offline distribution checksum mismatch: $relativePath"
    }
    $verified++
}
if ($verified -ne $distributionFiles.Count) { throw 'Incomplete offline distribution checksum manifest' }
Write-Output "Verified SHA256SUMS.txt for $verified distribution files."
Write-Output "Offline distribution created at $dest. Keep bundled-ai beside setup.exe."
