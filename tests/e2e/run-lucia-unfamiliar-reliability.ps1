# Repeated, independent native-chatbox research acceptance on websites outside fixed fixtures.
# Each attempt uses a fresh WebView2 profile, port and native app process.
# A pass requires the JS harness's evidence-checked completed status.
param(
  [ValidateSet('all','webdev','webdevlink','w3c','a11y','a11ylink','w3clink','mdnlink')][string]$Scenario='all',
  [ValidateRange(1,10)][int]$Repetitions=3,
  # Zero allocates a fresh loopback CDP port for every isolated trial. Fixed
  # base ports are opt-in only; concurrent native tests must not share 9741.
  [int]$BaseCdpPort=0,
  [string]$ActionModel='qwen3.5:0.8b',
  [string]$SupervisorModel='lfm3:1.7b',
  [switch]$RequireRecovery,
  [switch]$MeasuredStartupHeadroom,
  [switch]$CollectVerifierDiagnostics,
  [string]$ExecutablePath='',
  [string]$ReportPath=''
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if(-not $ExecutablePath){$ExecutablePath=Join-Path $root 'target\release\browsphere-core.exe'}
if(-not (Test-Path $ExecutablePath)){throw "Missing native executable: $ExecutablePath"}
# Never certify new source behavior by running an old native executable.
# This is a freshness gate, not a cryptographic build-provenance attestation.
$latestRust=Get-ChildItem (Join-Path $root 'src-tauri\src') -Filter '*.rs' -File -Recurse |
  Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
if($latestRust -and (Get-Item $ExecutablePath).LastWriteTimeUtc -lt $latestRust.LastWriteTimeUtc){
  throw "Native executable predates Rust source $($latestRust.FullName). Rebuild before real-Qwen acceptance."
}
if(-not $ReportPath){$ReportPath=Join-Path $root 'logs\lucia-unfamiliar-reliability.json'}
$cases=@(
  @{name='webdev';hosts='web.dev';url='https://web.dev/learn/accessibility';goal='Visit https://web.dev/learn/accessibility and report one specific recommendation from the official Learn Accessibility guide, citing a supporting passage from that exact website.'},
  @{name='webdevlink';hosts='web.dev';url='https://web.dev/learn/images';goal='Visit https://web.dev/learn and follow the site Images link to the Learn Images course, then report one specific topic taught in the course outline, citing an exact passage from that destination page.'},
  @{name='w3c';hosts='w3.org';url='https://www.w3.org/WAI/tutorials/images/';goal='Visit https://www.w3.org/WAI/tutorials/images/ and report one specific accessibility recommendation for informative images, citing the observed official W3C source.'},
  @{name='a11y';hosts='a11yproject.com';url='https://www.a11yproject.com/checklist/';goal='Visit https://www.a11yproject.com/checklist/ and report one specific accessibility recommendation about web controls from The A11Y Project checklist, citing an exact passage from that website.'},
  @{name='a11ylink';hosts='a11yproject.com';url='https://www.a11yproject.com/checklist/';goal='Visit https://www.a11yproject.com/ and follow the site Checklist link to its checklist page, then report one recommendation about descriptive link text citing an exact passage from the checklist.'},
  @{name='w3clink';hosts='w3.org';url='https://www.w3.org/WAI/tutorials/images/';goal='Visit https://www.w3.org/WAI/tutorials/ and follow the site Images link to its images tutorial page, then report one recommendation about alternative text for images citing an exact passage from the tutorial.'},
  @{name='mdnlink';hosts='developer.mozilla.org';url='https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Reference/Roles';goal='Visit https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA and follow the site Roles link to its Roles reference, then report one recommendation about accessible ARIA roles citing an exact passage from that reference.'}
)
if($Scenario -ne 'all'){$cases=@($cases | Where-Object {$_.name -eq $Scenario})}
$records=[System.Collections.Generic.List[object]]::new()
$counter=0
foreach($case in $cases){
  for($run=1;$run -le $Repetitions;$run++){
    # An isolated WebView2 shell consumes RAM before Lucia's native 2048 MiB
    # inference admission runs. The default launch gate reserves 1024 MiB.
    # Optional diagnostic mode remeasures post-start RAM before model dispatch.
    $availableMiB=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
    # Default acceptance retains the original conservative 3072 MiB gate.
    # Explicit diagnostic mode can launch with 512 MiB startup reserve,
    # but must remeasure RAM after WebView2 startup before any model task.
    $requiredLaunchMiB=if($MeasuredStartupHeadroom){2560}else{3072}
    # Windows free RAM can fluctuate by tens of MiB between launch checks.
    # Briefly resample only near the gate; never lower it or launch below it.
    if($availableMiB -ge ($requiredLaunchMiB - 128)){
      for($headroomRetry=0; $headroomRetry -lt 5 -and $availableMiB -lt $requiredLaunchMiB; $headroomRetry++){
        Start-Sleep -Seconds 2
        $availableMiB=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
      }
    }
    if($availableMiB -lt $requiredLaunchMiB){
      $message="Insufficient browser + model headroom: $availableMiB MiB free before launch, $requiredLaunchMiB MiB needed for 2048 MiB native minimum plus browser startup"
      $records.Add([ordered]@{case=$case.name;run=$run;passed=$false;run_started=$false;exit_code=2;seconds=0;final_status='resource_blocked';actions=0;model_actions=0;qwen_actions=0;findings=0;errors=@($message);log=''})
      Write-Output ("$($case.name) #$run SKIPPED: $message")
      continue
    }
    $counter++
    if($BaseCdpPort -gt 0){
      $port=$BaseCdpPort+$counter
    }else{
      # Reserve an OS-assigned loopback port temporarily instead of reusing a
      # global hard-coded port across independent WebView2 test processes.
      $listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
      try{$listener.Start();$port=$listener.LocalEndpoint.Port}
      finally{$listener.Stop()}
    }
    $trialId=[guid]::NewGuid().ToString('N')
    $profile=Join-Path $env:TEMP ('browsphere-unfamiliar-'+$trialId)
    # Never overwrite a previous trial or collide with another session's log.
    $logFile=Join-Path $root ("logs\unfamiliar-$($case.name)-$run-$trialId.log")
    $nativeDiagnosticLog=Join-Path $root ("logs\unfamiliar-$($case.name)-$run-$trialId-verifier-diagnostic.log")
    # A failed launch must never reuse an earlier trial's completed run ID.
    Set-Content -Path $logFile -Encoding UTF8 -Value ''
    if($CollectVerifierDiagnostics){Set-Content -Path $nativeDiagnosticLog -Encoding UTF8 -Value ''}
    New-Item -ItemType Directory -Force (Join-Path $profile 'Roaming'),(Join-Path $profile 'Local'),(Join-Path $profile 'WebView2') | Out-Null
    $started=Get-Date
    $app=$null
    $exitCode=-1
    $resourceBlockReason=$null
    try{
      $env:APPDATA=Join-Path $profile 'Roaming'
      $env:LOCALAPPDATA=Join-Path $profile 'Local'
      $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $profile 'WebView2'
      $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$port --remote-allow-origins=*"
      $env:LUCIA_CDP_PORT="$port"
      $env:LUCIA_TEST_GOAL=$case.goal
      $env:LUCIA_EXPECTED_HOSTS=$case.hosts
      $env:LUCIA_EXPECTED_SOURCE_URL=$case.url
      $env:LUCIA_TEST_ACTION_MODEL=$ActionModel
      $env:LUCIA_TEST_SUPERVISOR_MODEL=$SupervisorModel
      $env:LUCIA_REQUIRE_RECOVERY=if($RequireRecovery){'1'}else{'0'}
      if($CollectVerifierDiagnostics){
        # Explicit public-site test fixture only. Do not enable in regular runs;
        # native diagnostic stderr can contain untrusted text from those pages.
        $env:LUCIA_TEST_W1_VERIFIER_DIAGNOSTIC='1'
        $app=Start-Process -FilePath $ExecutablePath -WorkingDirectory $root -PassThru -RedirectStandardError $nativeDiagnosticLog
      }else{
        $app=Start-Process -FilePath $ExecutablePath -WorkingDirectory $root -PassThru
      }
      $ready=$false
      for($i=0;$i -lt 85;$i++){
        try{
          $pages=Invoke-RestMethod "http://127.0.0.1:$port/json" -TimeoutSec 2
          if(@($pages | Where-Object {$_.type -eq 'page' -and $_.url -like '*tauri.localhost*'}).Count -gt 0){$ready=$true;break}
        }catch{}
        Start-Sleep -Milliseconds 400
      }
      if(-not $ready){throw 'No isolated native chatbox CDP target'}
      if($MeasuredStartupHeadroom){
        # Measure the actual isolated WebView2 footprint before dispatching
        # the real model. Native inference independently enforces this floor.
        $afterStartupMiB=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
        if($afterStartupMiB -lt 2048){
          $resourceBlockReason="Insufficient local-model headroom after isolated WebView2 launch: $afterStartupMiB MiB free (2048 MiB native minimum)"
          throw $resourceBlockReason
        }
        Write-Output "MEASURED_POST_BROWSER_FREE_MIB=$afterStartupMiB"
      }
      Push-Location $root
      try {
        # Native Node stderr can become a PowerShell error record under
        # ErrorActionPreference=Stop. It must not skip LASTEXITCODE capture:
        # a failed real model trial still needs its genuine process exit code.
        $savedPreference=$ErrorActionPreference
        try {
          $ErrorActionPreference='Continue'
          & node 'tests\e2e\lucia-orchestrator-unfamiliar-live.cjs' *> $logFile
          $exitCode=$LASTEXITCODE
        } finally { $ErrorActionPreference=$savedPreference }
      } finally {Pop-Location}
    } catch {
      Add-Content -Path $logFile -Value ("RUNNER_ERROR: "+$_.Exception.Message)
    } finally {
      if($app){Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue}
      foreach($name in 'APPDATA','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','LUCIA_CDP_PORT','LUCIA_TEST_GOAL','LUCIA_EXPECTED_HOSTS','LUCIA_EXPECTED_SOURCE_URL','LUCIA_TEST_ACTION_MODEL','LUCIA_TEST_SUPERVISOR_MODEL','LUCIA_REQUIRE_RECOVERY','LUCIA_TEST_W1_VERIFIER_DIAGNOSTIC'){
        Remove-Item "Env:$name" -ErrorAction SilentlyContinue
      }
      # The disposable profile is never re-used; cleanup is best-effort.
      Remove-Item -LiteralPath $profile -Force -Recurse -ErrorAction SilentlyContinue
    }
    $raw=if(Test-Path $logFile){Get-Content -Raw $logFile}else{''}
    $resultLine=@($raw -split "\r?\n" | Where-Object {$_ -match '^ORCHESTRATOR_RESULT '}) | Select-Object -Last 1
    $result=$null
    if($resultLine){try{$result=($resultLine -replace '^ORCHESTRATOR_RESULT ','') | ConvertFrom-Json}catch{}}
    # A launched WebView is not an admitted Lucia run. Require a native run ID
    # or a captured live action before it enters the model-task denominator.
    $runStarted=([bool]($result -and $result.runId)) -or ($raw -match '(?m)^LIVE_ACTION ')
    $admissionFailed=(!$runStarted) -and ($raw -match 'Native task admission rejected')
    $uiLaunchFailed=(!$runStarted) -and ($raw -match 'No native task ID') -and ($raw -match '"launches":0')
    $harnessTransportFailed=(!$result) -and ($raw -match 'ORCHESTRATOR_LIVE_FAIL Error: CDP evaluation timeout')
    $passed=$runStarted -and (!$resourceBlockReason) -and $exitCode -eq 0 -and $null -ne $result -and $result.passed -eq $true -and $result.status -eq 'completed'
    $record=[ordered]@{
      case=$case.name; run=$run; passed=$passed; run_started=[bool]$runStarted
      verified_task=if($result){[bool]$result.verifiedTask}else{$false}
      exit_code=if($resourceBlockReason){2}else{$exitCode}
      seconds=[math]::Round(((Get-Date)-$started).TotalSeconds,1)
      final_status=if($resourceBlockReason){'resource_blocked'}elseif($admissionFailed){'admission_failed'}elseif($uiLaunchFailed){'ui_launch_failed'}elseif($harnessTransportFailed -or !$runStarted){'harness_failed'}elseif($result){$result.status}else{'no_verified_result'}
      actions=if($resourceBlockReason){0}elseif($result){$result.actions}else{0}
      model_actions=if($resourceBlockReason){0}elseif($result){$result.modelActions}else{0}
      model_progress_actions=if($resourceBlockReason){0}elseif($result){$result.modelProgressActions}else{0}
      observed_requested_link_clicks=if($result){$result.observedRequestedLinkClicks}else{0}
      native_link_recoveries=if($result){$result.nativeLinkRecoveries}else{0}
      qwen_actions=if($ActionModel -match '^qwen' -and $result){$result.modelActions}else{0}
      findings=if($resourceBlockReason){0}elseif($result){$result.findings}else{0}
      replans=if($result){$result.replans}else{0}
      supervisor_reviews=if($result){$result.supervisorReviews}else{0}
      stalled_observations=if($result){$result.stalledObservations}else{0}
      denied_actions=if($result){$result.deniedActions}else{0}
      failed_actions=if($result){$result.failedActions}else{0}
      source_path_verified=if($result){[bool]$result.sourcePathVerified}else{$false}
      recovery_verified=if($result){[bool]$result.recoveryVerified}else{$false}
      wrong_action_diagnoses=if($result){[int]$result.wrongActionDiagnoses}else{0}
      wrong_action_alternatives=if($result){[int]$result.wrongActionAlternatives}else{0}
      wrong_action_blocks=if($result){[int]$result.wrongActionBlocks}else{0}
      errors=if($resourceBlockReason){@($resourceBlockReason)}elseif($result){@($result.errors)}elseif($admissionFailed){@('Native task admission explicitly rejected before any model-driven action; inspect run log')}elseif($uiLaunchFailed){@('Native UI/harness did not launch the Lucia task; zero native launches observed')}elseif($harnessTransportFailed){@('CDP transport stalled while reading native result; task outcome is not measurable')}else{@('No admitted native run or machine-readable verified completion')}
      log=$logFile
      native_diagnostic_log=if($CollectVerifierDiagnostics){$nativeDiagnosticLog}else{''}
    }
    $records.Add($record)
    Write-Output ("{0} #{1}: {2}, status={3}, actions={4}" -f $case.name,$run,$(if($passed){'PASS'}else{'FAIL'}),$record.final_status,$record.actions)
  }
}
$passedCount=@($records | Where-Object {$_.passed}).Count
$verifiedTaskCount=@($records | Where-Object {$_.verified_task}).Count
$resourceBlocked=@($records | Where-Object {$_.final_status -eq 'resource_blocked'}).Count
$admissionFailedCount=@($records | Where-Object {$_.final_status -eq 'admission_failed'}).Count
$uiLaunchFailedCount=@($records | Where-Object {$_.final_status -eq 'ui_launch_failed'}).Count
$harnessFailedCount=@($records | Where-Object {$_.final_status -eq 'harness_failed'}).Count
# An action trace confirms admission, but a lost CDP connection gives no
# independently observed terminal outcome. Report that as inconclusive.
$executed=@($records | Where-Object {$_.run_started -and $_.final_status -ne 'harness_failed'}).Count
$failed=$executed-$passedCount
$report=[ordered]@{
  generated_utc=(Get-Date).ToUniversalTime().ToString('o')
  branch=(git -C $root rev-parse --abbrev-ref HEAD)
  commit=(git -C $root rev-parse --short HEAD)
  working_tree_dirty=[bool]@(git -C $root status --porcelain)
  executable_path=$ExecutablePath
  executable_sha256=(Get-FileHash -Algorithm SHA256 $ExecutablePath).Hash.ToLowerInvariant()
  action_model=$ActionModel;supervisor_model=$SupervisorModel
  total=$records.Count;executed=$executed;resource_blocked=$resourceBlocked
  admission_failed=$admissionFailedCount;ui_launch_failed=$uiLaunchFailedCount;harness_failed=$harnessFailedCount
  passed=$passedCount;failed=$failed;verified_task_runs=$verifiedTaskCount
  success_rate_percent=if($executed -gt 0){[math]::Round(100.0*$passedCount/$executed,1)}else{$null}
  attempts_verified_percent=if($records.Count -gt 0){[math]::Round(100.0*$passedCount/$records.Count,1)}else{$null}
  all_passed=($passedCount -eq $records.Count -and $resourceBlocked -eq 0 -and $admissionFailedCount -eq 0 -and $uiLaunchFailedCount -eq 0 -and $harnessFailedCount -eq 0)
  qualification='Only runs with a native run ID or live action enter the task-execution denominator. Resource-blocked, native-admission-failed, UI-launch-failed and harness-failed attempts are separate from model-driven task failures. A pass requires independent source evidence and a confirmed model-chosen action.'
  runs=@($records)
}
New-Item -ItemType Directory -Force (Split-Path -Parent $ReportPath)|Out-Null
$report | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 $ReportPath
# Site-independent failure clusters: do not have to inspect every URL's raw logs.
# This summarizes the report; it does not change any acceptance or pass decision.
& node (Join-Path $root 'tests\e2e\classify-lucia-failures.cjs') $ReportPath
Write-Output "REPORT: $ReportPath"
if(-not $report.all_passed){exit 1}
