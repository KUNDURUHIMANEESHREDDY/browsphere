# Requires a REAL, installed Ollama Qwen model, not a scripted mock.
# Repeated, independent native-chatbox research acceptance on websites outside fixed fixtures.
# Each attempt uses a fresh WebView2 profile, port and native app process.
# A pass requires the JS harness's evidence-checked completed status.
param(
  [ValidateSet('all','docs15','webdev','w3c','go','rustapi','django','postgres','sqlite')][string]$Scenario='all',
  [ValidateRange(1,10)][int]$Repetitions=2,
  [ValidateRange(60,280)][int]$AttemptBudgetSeconds=175,
  [int]$BaseCdpPort=9740,
  [string]$ActionModel='qwen2.5:3b-instruct',
  [string]$SupervisorModel='lfm3:1.7b',
  [switch]$RequireRecovery,
  [string]$ExecutablePath='',
  [string]$ReportPath=''
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'process-tree-metrics.ps1')
if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'Hosted real-model unfamiliar acceptance is restricted to an ephemeral CI Windows runner.'
}
$root=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if(-not $ExecutablePath){$ExecutablePath=Join-Path $root 'target\release\browsphere-core.exe'}
if(-not (Test-Path $ExecutablePath)){throw "Missing native executable: $ExecutablePath"}
$ExecutablePath=(Resolve-Path -LiteralPath $ExecutablePath).Path
$workingDirectory=(Split-Path -Parent $ExecutablePath)
$priorEnvironment=@{}
foreach($name in @('APPDATA','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','BROWSPHERE_E2E_CDP','LUCIA_CDP_PORT','LUCIA_TEST_GOAL','LUCIA_EXPECTED_HOSTS','LUCIA_EXPECTED_SOURCE_URL','LUCIA_EXPECTED_EVIDENCE_TERMS','LUCIA_TEST_ACTION_MODEL','LUCIA_TEST_SUPERVISOR_MODEL','LUCIA_REQUIRE_RECOVERY','LUCIA_TEST_ATTEMPT_TIMEOUT_MS','LUCIA_TEST_RESEARCH_DIAGNOSTIC')){
    $priorEnvironment[$name]=[Environment]::GetEnvironmentVariable($name,'Process')
}
if(-not $ReportPath){$ReportPath=Join-Path $root 'logs\lucia-unfamiliar-reliability.json'}
$legacyCases=@(
  @{name='webdev';hosts='web.dev';url='https://web.dev/learn/accessibility';terms='';goal='Visit https://web.dev/learn/accessibility and report one specific recommendation from the official Learn Accessibility guide, citing a supporting passage from that exact website.'},
  @{name='w3c';hosts='w3.org';url='https://www.w3.org/WAI/tutorials/images/';terms='';goal='Visit https://www.w3.org/WAI/tutorials/images/ and report one specific accessibility recommendation for informative images, citing the observed official W3C source.'}
)
$docsCases=@(
  @{name='go';hosts='go.dev';url='https://go.dev/doc/effective_go';terms='clear;idiomatic';goal='Visit https://go.dev/doc/, open the Effective Go documentation link, and report what the official Effective Go guide is for. Cite a supporting passage from the Effective Go page.'},
  @{name='rustapi';hosts='rust-lang.github.io';url='https://rust-lang.github.io/api-guidelines/naming.html';terms='uppercamelcase;snake case';goal='Visit https://rust-lang.github.io/api-guidelines/, open the Naming section, and report the official naming convention for type-level and value-level constructs. Cite the Naming page.'},
  @{name='django';hosts='docs.djangoproject.com';url='https://docs.djangoproject.com/en/6.1/topics/testing/overview/';terms='unittest;testcase';goal='Visit https://docs.djangoproject.com/en/6.1/topics/testing/, open Writing and running tests, and report why django.test.TestCase is preferred when tests access the database. Cite the official Django page.'},
  @{name='postgres';hosts='postgresql.org';url='https://www.postgresql.org/docs/current/ddl-constraints.html';terms='check;null';goal='Visit the current PostgreSQL Constraints documentation and report whether a CHECK constraint rejects a row when its expression evaluates to NULL, plus what constraint should be used when NULL values must be forbidden. Cite the official PostgreSQL page.'},
  @{name='sqlite';hosts='sqlite.org';url='https://www.sqlite.org/foreignkeys.html';terms='unique;parent key';goal='Visit https://www.sqlite.org/docs.html, open Foreign Key Support, find Required and Suggested Database Indexes, and report the index requirement for a parent key that is not the primary key. Cite the official SQLite page.'}
)
$allCases=@($legacyCases)+@($docsCases)
if($Scenario -eq 'all'){$cases=@($legacyCases)}
elseif($Scenario -eq 'docs15'){$cases=@($docsCases)}
else{$cases=@($allCases | Where-Object {$_.name -eq $Scenario})}
if($cases.Count -eq 0){throw "No acceptance cases selected for scenario $Scenario"}
$records=[System.Collections.Generic.List[object]]::new()
# Persist partial evidence after EVERY run. A CI deadline must not destroy
# earlier trial verdicts just because the sixth task was interrupted.
function Save-InterimReport {
  $passedCount=@($records | Where-Object {$_.passed}).Count
  $resourceBlocked=@($records | Where-Object {$_.final_status -eq 'resource_blocked'}).Count
  $admissionFailedCount=@($records | Where-Object {$_.final_status -eq 'admission_failed'}).Count
  $uiLaunchFailedCount=@($records | Where-Object {$_.final_status -eq 'ui_launch_failed'}).Count
  $harnessFailedCount=@($records | Where-Object {$_.final_status -eq 'harness_failed'}).Count
  $executed=$records.Count-$resourceBlocked-$admissionFailedCount-$uiLaunchFailedCount-$harnessFailedCount
  $report=[ordered]@{
    generated_utc=(Get-Date).ToUniversalTime().ToString('o')
    branch=(git -C $root rev-parse --abbrev-ref HEAD)
    commit=(git -C $root rev-parse --short HEAD)
    requested=($cases.Count*$Repetitions)
    total=$records.Count
    executed=$executed
    resource_blocked=$resourceBlocked
    admission_failed=$admissionFailedCount
    ui_launch_failed=$uiLaunchFailedCount
    harness_failed=$harnessFailedCount
    passed=$passedCount
    failed=($executed-$passedCount)
    all_passed=($records.Count -eq ($cases.Count*$Repetitions) -and
      $passedCount -eq $records.Count -and $resourceBlocked -eq 0)
    qualification='Incomplete or timed-out attempts are never successful. Only independently evidence-checked genuine-model browser tasks pass.'
    runs=@($records)
  }
  New-Item -ItemType Directory -Force (Split-Path -Parent $ReportPath) | Out-Null
  $report | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 $ReportPath
  return $report
}
$null=Save-InterimReport
$counter=0
foreach($case in $cases){
  for($run=1;$run -le $Repetitions;$run++){
    # An isolated WebView2 shell consumes RAM before Lucia's native 2048 MiB
    # inference admission runs. Reserve 1024 MiB for the new browser process;
    # this is a conservative test-launch budget, not a lowered safety gate.
    $availableMiB=[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1024)
    $requiredLaunchMiB=3072
    if($availableMiB -lt $requiredLaunchMiB){
      $message="Insufficient browser + model headroom: $availableMiB MiB free before launch, $requiredLaunchMiB MiB needed for 2048 MiB native minimum plus browser startup"
      $records.Add([ordered]@{case=$case.name;run=$run;passed=$false;exit_code=2;seconds=0;final_status='resource_blocked';actions=0;errors=@($message);log=''})
      $null=Save-InterimReport
      Write-Output ("$($case.name) #$run SKIPPED: $message")
      continue
    }
    $counter++
    $port=$BaseCdpPort+$counter
    $profile=Join-Path $env:TEMP ('browsphere-unfamiliar-'+[guid]::NewGuid().ToString('N'))
    $logDirectory=Join-Path $env:RUNNER_TEMP 'lucia-real-unfamiliar'
    New-Item -ItemType Directory -Force $logDirectory | Out-Null
    $logFile=Join-Path $logDirectory ("unfamiliar-$($case.name)-$run.log")
    New-Item -ItemType Directory -Force (Join-Path $profile 'Roaming'),(Join-Path $profile 'Local'),(Join-Path $profile 'WebView2') | Out-Null
    . (Join-Path $root "scripts\maintenance\test-profile-storage.ps1")
    Initialize-BrowsphereTestStorage $profile
    $started=Get-Date
    $app=$null
    $exitCode=-1
    $inference=@()
    $memorySample=$null
    $requests=@()
    try{
      $env:APPDATA=Join-Path $profile 'Roaming'
      $env:LOCALAPPDATA=Join-Path $profile 'Local'
      $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $profile 'WebView2'
      $env:BROWSPHERE_E2E_CDP='1'
      # Programmatic Tauri/WebView2 configuration is authoritative in E2E mode.
      # Remove any inherited environment override so every WebView in the shared
      # environment receives one consistent browser-argument set.
      Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -ErrorAction SilentlyContinue
      $env:LUCIA_CDP_PORT="$port"
      $env:LUCIA_TEST_GOAL=$case.goal
      $env:LUCIA_EXPECTED_HOSTS=$case.hosts
      $env:LUCIA_EXPECTED_SOURCE_URL=$case.url
      $env:LUCIA_EXPECTED_EVIDENCE_TERMS=$case.terms
      $env:LUCIA_TEST_ACTION_MODEL=$ActionModel
      $env:LUCIA_TEST_SUPERVISOR_MODEL=$SupervisorModel
      $env:LUCIA_REQUIRE_RECOVERY=if($RequireRecovery){'1'}else{'0'}
      $env:LUCIA_TEST_ATTEMPT_TIMEOUT_MS="$($AttemptBudgetSeconds*1000)"
      $env:LUCIA_TEST_RESEARCH_DIAGNOSTIC='1'
      $app=Start-Process -FilePath $ExecutablePath -WorkingDirectory $workingDirectory -PassThru
      $ready=$false
      for($i=0;$i -lt 85;$i++){
        try{
          $pages=Invoke-RestMethod "http://127.0.0.1:$port/json" -TimeoutSec 2
          if(@($pages | Where-Object {$_.type -eq 'page' -and $_.url -like '*tauri.localhost*'}).Count -gt 0){$ready=$true;break}
        }catch{}
        Start-Sleep -Milliseconds 400
      }
      if(-not $ready){throw 'No isolated native chatbox CDP target'}
      # Reuse Microsoft's upstream Playwright WebView2/CDP implementation
      # for read-only attachment proof before running the real Qwen task.
      & node (Join-Path $root 'tests\interop\playwright-native-shell.cjs')
      if($LASTEXITCODE -ne 0){throw 'Upstream Playwright could not attach to the native Lucia shell'}
      Push-Location $root
      try {
        & node 'tests\e2e\lucia-unfamiliar-source-acceptance.cjs' *> $logFile
        $exitCode=$LASTEXITCODE
      } finally {Pop-Location}
    } catch {
      Add-Content -Path $logFile -Value ("RUNNER_ERROR: "+$_.Exception.Message)
    } finally {
      if($app) {
        # Use Browsphere's existing exact PID-descendant sampler, not a
        # machine-wide total of unrelated WebView2 or Ollama processes.
        # End-of-run snapshot only: not peak, p95 live memory or a load test.
        try {
          $rows=@(Get-CimInstance Win32_Process |
            Select-Object ProcessId,ParentProcessId,Name,WorkingSetSize,PrivatePageCount)
          $memorySample=Get-BrowserProcessTreeSample -RootProcessId $app.Id -ProcessRows $rows
        } catch { $memorySample=$null }
        Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
      }
      # Capture only the explicitly allowlisted Ollama numeric counters from
      # this disposable run before its isolated profile is destroyed.
      $modelLog=Join-Path $profile 'Local\BrowsphereAI\logs\model.jsonl'
      if (Test-Path -LiteralPath $modelLog) {
        foreach ($line in Get-Content -LiteralPath $modelLog -ErrorAction SilentlyContinue) {
          try {
            $entry=$line | ConvertFrom-Json -ErrorAction Stop
            if ($entry.channel -eq 'model' -and $entry.event -eq 'ollama_action_inference') {
              $inference+=@($entry.fields)
            }
            if ($entry.channel -eq 'model' -and $entry.event -eq 'ollama_action_request') {
              $requests+=@($entry.fields)
            }
          } catch { }
        }
      }
      foreach($name in 'APPDATA','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','BROWSPHERE_E2E_CDP','LUCIA_CDP_PORT','LUCIA_TEST_GOAL','LUCIA_EXPECTED_HOSTS','LUCIA_EXPECTED_SOURCE_URL','LUCIA_EXPECTED_EVIDENCE_TERMS','LUCIA_TEST_ACTION_MODEL','LUCIA_TEST_SUPERVISOR_MODEL','LUCIA_REQUIRE_RECOVERY','LUCIA_TEST_ATTEMPT_TIMEOUT_MS','LUCIA_TEST_RESEARCH_DIAGNOSTIC'){
        [Environment]::SetEnvironmentVariable($name,$priorEnvironment[$name],'Process')
      }
      # The disposable profile is never re-used; cleanup is best-effort.
      Remove-Item -LiteralPath $profile -Force -Recurse -ErrorAction SilentlyContinue
      if (Test-Path -LiteralPath $profile) { Complete-BrowsphereTestStorage $profile $app $root }
    }
    $raw=if(Test-Path $logFile){Get-Content -Raw $logFile}else{''}
    $resultLine=@($raw -split "\r?\n" | Where-Object {$_ -match '^ORCHESTRATOR_RESULT '}) | Select-Object -Last 1
    $result=$null
    if($resultLine){try{$result=($resultLine -replace '^ORCHESTRATOR_RESULT ','') | ConvertFrom-Json}catch{}}
    $admissionFailed=(!$result) -and ($raw -match 'ADMISSION_DIAGNOSTIC|Native task admission rejected')
    $uiLaunchFailed=(!$result) -and (!$admissionFailed) -and ($raw -match 'No native task ID')
    $harnessFailed=(!$result) -and (!$admissionFailed) -and (!$uiLaunchFailed)
    $passed=$exitCode -eq 0 -and $null -ne $result -and $result.passed -eq $true -and $result.status -eq 'completed' -and
        $result.genuineModelUsed -eq $true -and $result.genuineResearchSelections -ge 1
    $record=[ordered]@{
      case=$case.name; run=$run; passed=$passed; exit_code=$exitCode
      seconds=[math]::Round(((Get-Date)-$started).TotalSeconds,1)
      final_status=if($result){$result.status}elseif($admissionFailed){'admission_failed'}elseif($uiLaunchFailed){'ui_launch_failed'}elseif($harnessFailed){'harness_failed'}else{'unknown_failure'}
      actions=if($result){$result.actions}else{0}

      # Only quantitative model diagnostics, never the user goal or raw DOM.
      model_performance=if($result){@($result.modelPerformance)}else{@()}
      ollama_inference_counters=@($inference)
      process_tree_end_sample=$memorySample
      qwen_research_selections=if($result){$result.genuineResearchSelections}else{0}
      verifier_models=if($result){@($result.verifierModels)}else{@()}

      ollama_request_sizes=@($requests)
      errors=if($result){@($result.errors)}else{@('No machine-readable verified completion')}
      log=$logFile
    }
    $records.Add($record)
    $null=Save-InterimReport
    # Show only bounded metadata from the public CI documentation tasks.
    $last=@($raw -split "\r?\n" | Where-Object {
      $_ -match '^(LIVE_HEARTBEAT|LIVE_ACTION|ORCHESTRATOR_RESULT|ORCHESTRATOR_LIVE_FAIL)'
    } | Select-Object -Last 5)
    foreach($item in $last){Write-Host ($item.Substring(0,[math]::Min(900,$item.Length)))}
    Write-Output ("{0} #{1}: {2}, status={3}, actions={4}" -f $case.name,$run,$(if($passed){'PASS'}else{'FAIL'}),$record.final_status,$record.actions)
  }
}
$passedCount=@($records | Where-Object {$_.passed}).Count
$resourceBlocked=@($records | Where-Object {$_.final_status -eq 'resource_blocked'}).Count
$admissionFailedCount=@($records | Where-Object {$_.final_status -eq 'admission_failed'}).Count
$uiLaunchFailedCount=@($records | Where-Object {$_.final_status -eq 'ui_launch_failed'}).Count
$harnessFailedCount=@($records | Where-Object {$_.final_status -eq 'harness_failed'}).Count
$executed=$records.Count-$resourceBlocked-$admissionFailedCount-$uiLaunchFailedCount-$harnessFailedCount
$failed=$executed-$passedCount
# Report observed end-to-end duration and native action model deadlines
# separately. Ollama counters only exist for completed HTTP responses;
# timed-out requests are represented by the outer Rust deadline event.
# Nearest-rank percentiles on six attempts are diagnostic, not statistically
# reliable production p99 measurements.
function Percentiles([object[]]$values) {
  $samples=[double[]]@($values | Where-Object { $null -ne $_ } | ForEach-Object { [double]$_ })
  if($samples.Count -eq 0){return [ordered]@{samples=0;p50=$null;p95=$null;p99=$null}}
  return [ordered]@{
    samples=$samples.Count
    p50=(Get-NearestRankPercentile -Values $samples -Quantile 0.5)
    p95=(Get-NearestRankPercentile -Values $samples -Quantile 0.95)
    p99=(Get-NearestRankPercentile -Values $samples -Quantile 0.99)
  }
}
$taskDurations=@($records | Where-Object {$_.final_status -ne 'resource_blocked'} | ForEach-Object {$_.seconds})
$actionPerf=@($records | ForEach-Object {$record=$_; @($record.model_performance) | Where-Object {$null -ne $_ -and $null -ne $_.wall_ms}})
$actionTimes=@($actionPerf | ForEach-Object {$_.wall_ms})
$treeWorkingSets=@($records | Where-Object { $null -ne $_.process_tree_end_sample } |
  ForEach-Object { $_.process_tree_end_sample.process_tree_working_set_mb })
$actionTimeouts=@($actionPerf | Where-Object {$_.timed_out -eq $true}).Count
$report=[ordered]@{
  generated_utc=(Get-Date).ToUniversalTime().ToString('o')
  branch=(git -C $root rev-parse --abbrev-ref HEAD)
  commit=(git -C $root rev-parse --short HEAD)
  total=$records.Count;executed=$executed;resource_blocked=$resourceBlocked
  admission_failed=$admissionFailedCount;ui_launch_failed=$uiLaunchFailedCount;harness_failed=$harnessFailedCount
  passed=$passedCount;failed=$failed
  all_passed=($passedCount -eq $records.Count -and $resourceBlocked -eq 0)
  latency_summary=[ordered]@{
    task_elapsed_seconds=(Percentiles $taskDurations)
    native_action_wall_ms=(Percentiles $actionTimes)
    installed_process_tree_end_working_set_mb=(Percentiles $treeWorkingSets)
    native_action_timeout_events=$actionTimeouts
    scope='Ephemeral hosted Windows real-model tasks only; memory is a single end-of-run owned-process snapshot, not peak. Six attempts cannot establish release-grade p99.'
  }
  qualification='Resource, admission, UI-launch and harness failures never count as model-driven trials. A real pass needs independent source evidence and final task verification.'
  runs=@($records)
}
New-Item -ItemType Directory -Force (Split-Path -Parent $ReportPath)|Out-Null
$report | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 $ReportPath
Write-Output "REPORT: $ReportPath"
if(-not $report.all_passed){exit 1}
