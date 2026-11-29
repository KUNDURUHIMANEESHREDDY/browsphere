# Native real-website acceptance. No mocked models, browser or verifier.
# Keeps local-only experimental Ollama separate from a user's own Ollama instance.
param(
  [ValidateRange(1,3)][int]$Repetitions=2,
  [string]$ExecutablePath='',
  [ValidateSet('w3clink','a11ylink','mdnlink')][string[]]$Scenarios=@('w3clink','a11ylink','mdnlink')
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$models=Join-Path $root 'dist\Compact-Candidate\bundled-ai\models'
$ollama=Join-Path $root 'src-tauri\bundled-ai\runtime\ollama.exe'
$binary=if($ExecutablePath){$ExecutablePath}else{Join-Path $root 'target\debug\browsphere-core.exe'}
$runner=Join-Path $root 'tests\e2e\run-lucia-unfamiliar-reliability.ps1'
$latest=Get-ChildItem (Join-Path $root 'src-tauri\src') -Recurse -File -Filter '*.rs' | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
if(!(Test-Path $ollama) -or !(Test-Path $binary) -or !(Test-Path $models)){throw 'Missing native binary, private model runtime or compact models'}
if((Get-Item $binary).LastWriteTimeUtc -lt $latest.LastWriteTimeUtc){throw 'Native executable is stale; rebuild first'}
$free=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
for($attempt=0; $attempt -lt 8 -and $free -lt 3300; $attempt++){
  Start-Sleep -Seconds 2
  $free=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
}
if($free -lt 3300){throw "Resource-blocked: $free MiB free before compact inference; require >=3300 MiB"}
$tcp=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
$tcp.Start();$port=$tcp.LocalEndpoint.Port;$tcp.Stop()
$names=@('OLLAMA_HOST','OLLAMA_MODELS','OLLAMA_NO_CLOUD','OLLAMA_LLM_LIBRARY','OLLAMA_MAX_LOADED_MODELS','OLLAMA_NUM_PARALLEL','LUCIA_TEST_LOCAL_OLLAMA_URL')
$previous=@{}
foreach($name in $names){$previous[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
$env:OLLAMA_HOST="127.0.0.1:$port"
$env:OLLAMA_MODELS=$models
$env:OLLAMA_NO_CLOUD='1'
$env:OLLAMA_LLM_LIBRARY='cpu'
$env:OLLAMA_MAX_LOADED_MODELS='1'
$env:OLLAMA_NUM_PARALLEL='1'
$env:LUCIA_TEST_LOCAL_OLLAMA_URL="http://127.0.0.1:$port"
$server=$null
$fail=0
try {
  $logs=Join-Path $root 'logs'
  $server=Start-Process -FilePath $ollama -ArgumentList 'serve' -WorkingDirectory (Split-Path $ollama) -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $logs 'gemma-three-site-private-ollama.stderr.log') -RedirectStandardOutput (Join-Path $logs 'gemma-three-site-private-ollama.stdout.log')
  $ready=$false
  for($i=0;$i -lt 70;$i++){try{$tags=Invoke-RestMethod "http://127.0.0.1:$port/api/tags" -TimeoutSec 2;$ready=$true;break}catch{if($server.HasExited){break};Start-Sleep -Milliseconds 500}}
  if(!$ready -or @($tags.models.name) -notcontains 'gemma3:1b'){throw 'Private Gemma Ollama endpoint not ready'}
  Write-Output "PRIVATE_GEMMA_READY port=$port"
  foreach($scenario in $Scenarios){
    $report=Join-Path $logs "lucia-gemma-$scenario-repeat-20261127.json"
    Write-Output "START_NATIVE_ACCEPTANCE scenario=$scenario repetitions=$Repetitions"
    & $runner -Scenario $scenario -Repetitions $Repetitions -ActionModel 'gemma3:1b' -SupervisorModel 'gemma3:1b' -ExecutablePath $binary -ReportPath $report -MeasuredStartupHeadroom -CollectVerifierDiagnostics
    $code=$LASTEXITCODE
    if($code -ne 0){$fail++}
    Write-Output "SITE_RESULT scenario=$scenario runner_exit=$code report=$report"
  }
} finally {
  if($server -and !$server.HasExited){& taskkill.exe /PID $server.Id /T /F 2>$null | Out-Null}
  foreach($name in $names){[Environment]::SetEnvironmentVariable($name,$previous[$name],'Process')}
}
if($fail -gt 0){exit 1}
