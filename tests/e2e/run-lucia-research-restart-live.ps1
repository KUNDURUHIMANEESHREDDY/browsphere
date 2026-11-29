param(
  [ValidateSet('prepare','restart')][string]$Mode='prepare',
  [string]$ExecutablePath='',
  [string]$LocalModel='qwen3.5:0.8b',
  [int]$CdpPort=9493
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if(-not $ExecutablePath){$ExecutablePath=Join-Path $root 'target\debug\browsphere-core.exe'}
if(-not (Test-Path -LiteralPath $ExecutablePath)){throw "Missing executable: $ExecutablePath"}
$free=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
if($free -lt 2560){Write-Output "RESOURCE_BLOCKED before launch: $free MiB free";exit 2}
$profile=Join-Path $env:TEMP 'browsphere-research-resume-native-20261128'
if($Mode -eq 'prepare' -and (Test-Path $profile)){
  Remove-Item -LiteralPath $profile -Force -Recurse
}
New-Item -ItemType Directory -Force (Join-Path $profile 'Local'),(Join-Path $profile 'Roaming'),(Join-Path $profile 'WebView2') | Out-Null
$env:APPDATA=Join-Path $profile 'Roaming'
$env:LOCALAPPDATA=Join-Path $profile 'Local'
$env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $profile 'WebView2'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$CdpPort --remote-allow-origins=*"
$env:LUCIA_CDP_PORT="$CdpPort"
$env:BROWSER_CDP_PORT="$CdpPort"
$env:LUCIA_TEST_LOCAL_MODEL=$LocalModel
$env:LUCIA_RESEARCH_MODE=$Mode
$logs=Join-Path $root 'logs\lucia-research-restart-native-20261128'
New-Item -ItemType Directory -Force $logs | Out-Null
$log=Join-Path $logs ("$Mode-native.log")
$app=$null
try{
  $app=Start-Process -FilePath $ExecutablePath -WorkingDirectory $root -PassThru
  Write-Output "NATIVE_RESEARCH_RUN mode=$Mode pid=$($app.Id) cdp=$CdpPort"
  $ready=$false
  for($i=0;$i -lt 120;$i++){
    if($app.HasExited){throw 'Native app exited before WebView2 became available'}
    try{
      $pages=Invoke-RestMethod -Uri "http://127.0.0.1:$CdpPort/json" -TimeoutSec 2
      if(@($pages|Where-Object {$_.url -like '*tauri.localhost*'}).Count -gt 0){$ready=$true;break}
    }catch{}
    Start-Sleep -Milliseconds 300
  }
  if(-not $ready){throw 'Native WebView2 CDP target unavailable'}
  $after=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
  Write-Output "AFTER_STARTUP_FREE_MIB=$after"
  if($after -lt 2048){Write-Output "RESOURCE_BLOCKED after launch: $after MiB free";exit 2}
  & node (Join-Path $root 'tests\e2e\lucia-research-restart-live.cjs') 2>&1 | Tee-Object -FilePath $log
  $result=$LASTEXITCODE
  Write-Output "RESEARCH_RESUME_MODE_EXIT=$result mode=$Mode"
  Write-Output "RUN_LOG=$log"
  exit $result
}finally{
  if($app){Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue}
  Write-Output 'ISOLATED_BROWSER_CLOSED'
}
