# Disposable native WebView2 P1 model grounding acceptance matrix.
# Real installed Ollama inference. No mocks, personal profiles, or credentials.
param(
  [string]$ExecutablePath='',
  [string[]]$Models=@('qwen3.5:0.8b','lfm3:1.7b'),
  [int]$BaseCdpPort=9980,
  [int]$MinFreeMiB=3400,
  [string]$ReportPath=''
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if(-not $ExecutablePath){$ExecutablePath=Join-Path $root 'target\release\browsphere-core.exe'}
if(-not (Test-Path $ExecutablePath)){throw "Fresh executable missing: $ExecutablePath"}
if(-not $ReportPath){$ReportPath=Join-Path $root 'logs\p1-grounding-model-matrix.json'}
$cases=@(
  @{name='original';variant=0;negative=0},
  @{name='reversed';variant=1;negative=0},
  @{name='rotated';variant=2;negative=0},
  @{name='missing-answer';variant=0;negative=1}
)
$installed=Invoke-RestMethod 'http://127.0.0.1:11434/api/tags' -TimeoutSec 8
$available=@($installed.models|ForEach-Object { $_.name })
$results=@()
$index=0
try {
  foreach($model in $Models){
    if($available -notcontains $model){throw "Model not installed in Ollama: $model"}
    foreach($case in $cases){
      $index++
      $free=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
      $compilers=@(Get-Process -Name cargo,rustc -ErrorAction SilentlyContinue).Count
      $status='resource_blocked'
      $checks=$null
      $taskStatus=''
      $actualHost=''
      $modelActionCount=0
      $nativeRecoveryCount=0
      $exitCode=2
      $safeName=$model -replace '[^a-zA-Z0-9-]','_'
      $log=Join-Path $root ("logs\p1-$safeName-$($case.name).log")
      if($free -ge $MinFreeMiB -and $compilers -eq 0){
        $env:LUCIA_MODEL_DECISION_TEST='1'
        $env:LUCIA_MODEL_DECISION_VARIANT=[string]$case.variant
        $env:LUCIA_MODEL_NEGATIVE_TEST=[string]$case.negative
        $env:LUCIA_TEST_LOCAL_MODEL=$model
        $env:LUCIA_TEST_PLANNER_MODEL=$model
        $env:LUCIA_TEST_SUPERVISOR_MODEL=$model
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'run-lucia-cross-site-live.ps1') -ExecutablePath $ExecutablePath -CdpPort ($BaseCdpPort+$index) *> $log
        $exitCode=$LASTEXITCODE
        $line=Get-Content $log -ErrorAction SilentlyContinue|
          Where-Object {$_ -like 'MODEL_DECISION_RESULT *'}|Select-Object -Last 1
        if($line){
          try {
            $trial=($line -replace '^MODEL_DECISION_RESULT ','')|ConvertFrom-Json
            $checks=$trial.checks
            $taskStatus=$trial.task.status
            $actualHost=if($trial.after.observed){([uri]$trial.after.observed).AbsolutePath}else{''}
            $modelActionCount=@($trial.task.actions|Where-Object{$_.modelRoute -like "*ollama:$model*"}).Count
            $nativeRecoveryCount=@($trial.task.actions|Where-Object{$_.modelRoute -match 'recovery|prerequisite|review:'}).Count
            $status=if($exitCode -eq 0 -and $trial.pass -eq $true){'passed'}else{'failed_acceptance'}
          }catch{$status='invalid_evidence'}
        }else{$status='no_decision_result'}
      }
      $results+=@{model=$model;case=$case.name;negative=($case.negative -eq 1);
        status=$status;exit_code=$exitCode;free_mib=$free;checks=$checks;
        task_status=$taskStatus;final_path=$actualHost;
        model_actions=$modelActionCount;native_recovery_actions=$nativeRecoveryCount;
        log=$log}
      Write-Output ("P1_MATRIX_CASE "+($results[-1] | ConvertTo-Json -Compress -Depth 6))
    }
  }
}finally{
  foreach($name in 'LUCIA_MODEL_DECISION_TEST','LUCIA_MODEL_DECISION_VARIANT',
    'LUCIA_MODEL_NEGATIVE_TEST','LUCIA_TEST_LOCAL_MODEL',
    'LUCIA_TEST_PLANNER_MODEL','LUCIA_TEST_SUPERVISOR_MODEL'){
      Remove-Item "Env:$name" -ErrorAction SilentlyContinue
  }
}
$pass=@($results|Where-Object{$_.status -eq 'passed'}).Count
$blocked=@($results|Where-Object{$_.status -eq 'resource_blocked'}).Count
$failed=$results.Count-$pass-$blocked
$summary=[ordered]@{
  generated_utc=(Get-Date).ToUniversalTime().ToString('o')
  executable=$ExecutablePath
  acceptance='Model-selected action, observed progress, independently verified completion, and zero false completion. Fixture is a local disposable site, not an unfamiliar public website.'
  models=$Models;total=$results.Count;passed=$pass;failed=$failed;resource_blocked=$blocked;
  all_passed=($pass -eq $results.Count);results=$results
}
New-Item -ItemType Directory -Force (Split-Path $ReportPath -Parent)|Out-Null
$summary|ConvertTo-Json -Depth 9|Set-Content $ReportPath -Encoding UTF8
Write-Output ('P1_MATRIX_SUMMARY '+(@{total=$results.Count;passed=$pass;failed=$failed;resource_blocked=$blocked;report=$ReportPath}|ConvertTo-Json -Compress))
if($pass -ne $results.Count){exit 1}
