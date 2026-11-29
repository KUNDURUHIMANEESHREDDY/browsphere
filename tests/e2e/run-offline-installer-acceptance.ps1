param(
    [Parameter(Mandatory=$true)][string]$Distribution,
    [switch]$RequireCleanMachine,
    [switch]$StartupOnly
)
$ErrorActionPreference = 'Stop'
$dist = (Resolve-Path -LiteralPath $Distribution).Path
$setup = Join-Path $dist 'Browsphere-Offline-setup.exe'
$source = Join-Path $dist 'bundled-ai'
if (!(Test-Path $setup -PathType Leaf) -or !(Test-Path $source -PathType Container)) { throw 'Incomplete distribution: setup and bundled-ai required' }
$registries = @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall')
$installed = @(foreach($reg in $registries) { if(Test-Path $reg){ Get-ChildItem $reg | ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.DisplayName -match 'Browsphere|Ollama' } } })
if ($installed | Where-Object DisplayName -eq 'Browsphere Offline') { throw 'Offline installation already registered; use a disposable VM instead' }
if ($RequireCleanMachine -and ($installed.Count -gt 0 -or (Get-Command ollama.exe -ErrorAction SilentlyContinue) -or (Test-Path (Join-Path $HOME '.ollama')) -or (Get-Process ollama -ErrorAction SilentlyContinue))) { throw 'Clean-machine gate: pre-existing Browsphere or Ollama detected' }
if (!$RequireCleanMachine) { Write-Host 'SAME-HOST ISOLATED TEST ONLY; not clean-machine evidence' }
$files = @(Get-ChildItem -LiteralPath $source -Recurse -File)
if (!$files.Count) { throw 'Empty bundled payload' }
$models = Join-Path $source 'models'
foreach ($name in @('qwen3.5/0.8b','lfm3/1.7b','lfm3-vl/2b')) {
    $manifest = Get-Content -LiteralPath (Join-Path $models "manifests/registry.ollama.ai/library/$name") -Raw | ConvertFrom-Json
    foreach($layer in @($manifest.config)+@($manifest.layers)) {
        if($layer.digest -notmatch '^sha256:[0-9a-f]{64}$'){throw 'Invalid model digest'}
        $blob = Join-Path $models ('blobs/'+$layer.digest.Replace(':','-'))
        if((Get-Item -LiteralPath $blob).Length -ne $layer.size -or (Get-FileHash -LiteralPath $blob).Hash.ToLowerInvariant() -ne $layer.digest.Substring(7)){throw "Invalid model blob: $blob"}
    }
    Write-Host "PASS source model integrity: $name"
}
$root = Join-Path ([IO.Path]::GetTempPath()) ('Browsphere-offline-acceptance-'+[guid]::NewGuid().ToString('N'))
$destination = Join-Path $root 'install'
New-Item -ItemType Directory -Path $root | Out-Null
$app = $null
$uninstalled = $false
$envNames=@('APPDATA','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','OLLAMA_HOST','OLLAMA_MODELS')
$old=@{}
foreach($name in $envNames){$old[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
try {
    $p = Start-Process -FilePath $setup -ArgumentList "/S /D=$destination" -Wait -PassThru
    if($p.ExitCode -ne 0){throw "Installer exited $($p.ExitCode)"}
    $exe = Join-Path $destination 'browsphere-core.exe'
    if(!(Test-Path -LiteralPath $exe)){throw 'Installed executable missing'}
    foreach($file in $files){
        $relative = $file.FullName.Substring($source.Length+1)
        $copy=Join-Path (Join-Path $destination 'bundled-ai') $relative
        if((Get-Item -LiteralPath $copy).Length -ne $file.Length -or (Get-FileHash -LiteralPath $copy).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash){throw "Installed payload mismatch: $relative"}
    }
    Write-Host "PASS installation and all $($files.Count) payload files"
    $env:APPDATA=Join-Path $root 'Roaming'
    $env:LOCALAPPDATA=Join-Path $root 'Local'
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $root 'WebView2'
    $env:OLLAMA_HOST='127.0.0.1:1'
    $env:OLLAMA_MODELS=Join-Path $root 'empty-system-models'
    New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA,$env:WEBVIEW2_USER_DATA_FOLDER,$env:OLLAMA_MODELS | Out-Null
    $listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
    $listener.Start(); $port=$listener.LocalEndpoint.Port; $listener.Stop()
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$port --remote-debugging-address=127.0.0.1"
    $app=Start-Process -FilePath $exe -WorkingDirectory $destination -PassThru
    $nodeArgs = @((Join-Path $PSScriptRoot 'bundled-ai-smoke.cjs'), $port.ToString())
    if($StartupOnly){$nodeArgs += '--startup-only'}
    & node @nodeArgs
    if($LASTEXITCODE -ne 0){throw 'Installed app inference smoke failed'}
    if($StartupOnly){Write-Host 'PASS installed app startup and private model routing; inference skipped'} else {Write-Host 'PASS installed app private model routing and real Qwen inference'}
} finally {
    if($app -and !$app.HasExited) { & taskkill.exe /PID $app.Id /T /F | Out-Null }
    foreach($name in $envNames){[Environment]::SetEnvironmentVariable($name,$old[$name],'Process')}
    $uninstaller=Join-Path $destination 'uninstall.exe'
    if(Test-Path -LiteralPath $uninstaller){
        $u=Start-Process -FilePath $uninstaller -ArgumentList '/S' -PassThru -Wait
        if($u.ExitCode -eq 0 -and !(Test-Path (Join-Path $destination 'browsphere-core.exe')) -and !(Test-Path (Join-Path $destination 'bundled-ai'))){$uninstalled=$true;Write-Host 'PASS uninstall removed application and payload'}
        else{Write-Warning "Uninstall cleanup incomplete: $destination"}
    }
    Write-Host "Test evidence directory: $root"
}
if(!$uninstalled){throw 'Uninstall acceptance failed'}
Write-Host 'PASS isolated installer acceptance (only clean-machine evidence when run on a fresh VM)'

