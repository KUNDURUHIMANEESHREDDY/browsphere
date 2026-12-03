# Repeated, independent native-chatbox research acceptance on websites outside fixed fixtures.
# Each attempt uses a fresh WebView2 profile, port and native app process.
# A pass requires the JS harness's evidence-checked completed status.
param(
  [ValidateSet('all','webdev','w3c','w3clink','unfamiliar5','go-doc','rust-api','django-test','postgres-constraints','sqlite-foreignkeys')][string]$Scenario='all',
  [ValidateRange(1,10)][int]$Repetitions=3,
  # Allocate a separate loopback port by default.
  [ValidateRange(0,65000)][int]$BaseCdpPort=0,
  [string]$ActionModel='qwen3.5:0.8b',
  [string]$SupervisorModel='lfm3:1.7b',
  [switch]$RequireRecovery,
  [switch]$MeasuredStartupHeadroom,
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
  @{name='w3c';hosts='w3.org';url='https://www.w3.org/WAI/tutorials/images/';goal='Visit https://www.w3.org/WAI/tutorials/images/ and report one specific accessibility recommendation for informative images, citing the observed official W3C source.'},
  @{name='w3clink';hosts='w3.org';url='https://www.w3.org/WAI/tutorials/images/informative/';goal='Visit https://www.w3.org/WAI/tutorials/images/ and follow the Informative Images link, then report one recommendation about alternative text, citing a supporting passage.'}
)
# Separate held-out sites from the historical W3C/web.dev acceptance suite.
# Expected destinations and topic checks are test-only; they never enter model prompts.
$unfamiliarCases=@(
  @{name='go-doc';hosts='go.dev';url='https://go.dev/doc/effective_go';topic='comments|documentation';goal='Visit https://go.dev/doc/effective_go and report one recommendation about documentation comments, citing a supporting passage.'},
  @{name='rust-api';hosts='rust-lang.github.io';url='https://rust-lang.github.io/api-guidelines/naming.html';topic='case|naming|name';goal='Visit https://rust-lang.github.io/api-guidelines/naming.html and report one recommendation about naming conventions, citing a supporting passage.'},
  @{name='django-test';hosts='docs.djangoproject.com';url='https://docs.djangoproject.com/en/5.2/topics/testing/';topic='test|testing';goal='Visit https://docs.djangoproject.com/en/5.2/topics/ and follow the Testing in Django link, then report one recommendation about testing, citing a supporting passage.'},
  @{name='postgres-constraints';hosts='postgresql.org';url='https://www.postgresql.org/docs/current/ddl-constraints.html';topic='constraint|foreign key|check';goal='Visit https://www.postgresql.org/docs/current/ddl-constraints.html and report one recommendation about check constraints, citing a supporting passage.'},
  @{name='sqlite-foreignkeys';hosts='sqlite.org';url='https://www.sqlite.org/foreignkeys.html';topic='index|foreign key';goal='Visit https://www.sqlite.org/foreignkeys.html and report one recommendation about indexing foreign keys, citing a supporting passage.'}
)
if($Scenario -eq 'unfamiliar5'){$cases=$unfamiliarCases}
elseif($Scenario -ne 'all'){$cases=@(($cases+$unfamiliarCases) | Where-Object {$_.name -eq $Scenario})}
if($cases.Count -eq 0){throw 'No acceptance scenarios selected'}
New-Item -ItemType Directory -Force (Join-Path $root 'logs') | Out-Null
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
      $records.Add([ordered]@{case=$case.name;run=$run;passed=$false;run_started=$false;exit_code=2;seconds=0;final_status='resource_blocked';actions=0;model_actions=0;model_progress_actions=0;qwen_actions=0;findings=0;errors=@($message);log=''})
      Write-Output ("$($case.name) #$run SKIPPED: $message")
      continue
    }
    $counter++
    if($BaseCdpPort -gt 0){
      $port=$BaseCdpPort+$counter
    }else{
      $listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
      try{$listener.Start();$port=$listener.LocalEndpoint.Port}
      finally{$listener.Stop()}
    }
    $trialId=[guid]::NewGuid().ToString('N')
    $profile=Join-Path $env:TEMP ('browsphere-unfamiliar-'+$trialId)
    $logFile=Join-Path $root ("logs\unfamiliar-$($case.name)-$run-$trialId.log")
    Set-Content -LiteralPath $logFile -Value '' -Encoding UTF8
    New-Item -ItemType Directory -Force (Join-Path $profile 'Roaming'),(Join-Path $profile 'Local'),(Join-Path $profile 'WebView2') | Out-Null
    . (Join-Path $root "scripts\maintenance\test-profile-storage.ps1")
    Initialize-BrowsphereTestStorage $profile
    $started=Get-Date
    $app=$null
    $exitCode=-1
    $nativeExitCode=$null
    $nativeExitedBeforeCleanup=$false
    $resourceBlockReason=$null
    $envNames=@('APPDATA','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','LUCIA_CDP_PORT','LUCIA_TEST_GOAL','LUCIA_EXPECTED_HOSTS','LUCIA_EXPECTED_SOURCE_URL','LUCIA_TEST_ACTION_MODEL','LUCIA_TEST_SUPERVISOR_MODEL','LUCIA_REQUIRE_RECOVERY','RUST_LOG','LUCIA_EXPECTED_TOPIC')
    $savedEnv=@{}
    foreach($name in $envNames){$savedEnv[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
    try{
      $env:APPDATA=Join-Path $profile 'Roaming'
      $env:LOCALAPPDATA=Join-Path $profile 'Local'
      $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $profile 'WebView2'
      $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$port --remote-allow-origins=*"
      $env:LUCIA_CDP_PORT="$port"
      $env:LUCIA_TEST_GOAL=$case.goal
      $env:LUCIA_EXPECTED_HOSTS=$case.hosts
      $env:LUCIA_EXPECTED_SOURCE_URL=$case.url
      $env:LUCIA_EXPECTED_TOPIC=$case.topic
      $env:LUCIA_TEST_ACTION_MODEL=$ActionModel
      $env:LUCIA_TEST_SUPERVISOR_MODEL=$SupervisorModel
      $env:LUCIA_REQUIRE_RECOVERY=if($RequireRecovery){'1'}else{'0'}
      $env:RUST_LOG='warn,browsphere_core::agent::dom_extractor=warn'
      $nativeLog=$logFile+'.native.stderr'
      $app=Start-Process -FilePath $ExecutablePath -WorkingDirectory $root -PassThru -RedirectStandardError $nativeLog -RedirectStandardOutput ($logFile+'.native.stdout')
      $ready=$false
      for($i=0;$i -lt 85;$i++){
        $app.Refresh()
        if($app.HasExited){throw "Native browser exited before CDP readiness: $($app.ExitCode)"}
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
      if($app){
        $app.Refresh()
        if($app.HasExited){
          $nativeExitedBeforeCleanup=$true
          $nativeExitCode=$app.ExitCode
          Add-Content -Path $logFile -Value "NATIVE_EXIT_BEFORE_CLEANUP: $nativeExitCode"
        }else{
          # Only stop the process handle created for this disposable profile.
          # Do not terminate by executable name or reuse the user's profile.
          try{$app.Kill();$app.WaitForExit(5000) | Out-Null}catch{}
          Add-Content -Path $logFile -Value 'NATIVE_TEST_CLEANUP_REQUESTED'
        }
      }
      foreach($name in $envNames){
        [Environment]::SetEnvironmentVariable($name,$savedEnv[$name],'Process')
      }
      # Preserve only the app's sanitized diagnostic channels, not page data,
      # credentials, storage or raw WebView2 profiles.
      foreach($channel in @('crash','runtime','errors')){
        $source=Join-Path $profile "Local\BrowsphereAI\logs\$channel.jsonl"
        if(Test-Path -LiteralPath $source){Copy-Item -LiteralPath $source -Destination ($logFile+'.'+$channel+'.jsonl') -ErrorAction SilentlyContinue}
      }
      # The disposable profile is never re-used; cleanup is best-effort.
      Remove-Item -LiteralPath $profile -Force -Recurse -ErrorAction SilentlyContinue
      if (Test-Path -LiteralPath $profile) { Complete-BrowsphereTestStorage $profile $app $root }
    }
    $raw=if(Test-Path $logFile){Get-Content -Raw $logFile}else{''}
    $resultLine=@($raw -split "\r?\n" | Where-Object {$_ -match '^ORCHESTRATOR_RESULT '}) | Select-Object -Last 1
    $result=$null
    if($resultLine){try{$result=($resultLine -replace '^ORCHESTRATOR_RESULT ','') | ConvertFrom-Json}catch{}}
    if($result -and @($result.errors | Where-Object { $_ -match 'Local inference deferred: less than 2 GiB of available RAM' }).Count -gt 0){
      $resourceBlockReason='Local inference fell below the native 2 GiB RAM admission floor during the live trial'
    }
    $runStarted=([bool]($result -and $result.runId)) -or ($raw -match '(?m)^LIVE_ACTION ')
    $admissionFailed=(!$runStarted) -and ($raw -match 'Native task admission rejected')
    $uiLaunchFailed=(!$runStarted) -and ($raw -match 'No native task ID|Native chat input is not ready|No native app UI exposed over CDP|No isolated native chatbox CDP target')
    $measurable=([bool]($result -and $result.runId -and $result.status))
    $passed=$measurable -and (!$resourceBlockReason) -and (!$nativeExitedBeforeCleanup) -and $exitCode -eq 0 -and $result.passed -eq $true -and $result.status -eq 'completed' -and [int]$result.modelProgressActions -gt 0
    $record=[ordered]@{
      case=$case.name; run=$run; passed=$passed; run_started=[bool]$runStarted; exit_code=if($resourceBlockReason){2}else{$exitCode}
      native_exit_before_cleanup=$nativeExitedBeforeCleanup; native_exit_code=$nativeExitCode
      seconds=[math]::Round(((Get-Date)-$started).TotalSeconds,1)
      final_status=if($nativeExitedBeforeCleanup){'native_exit'}elseif($resourceBlockReason){'resource_blocked'}elseif($admissionFailed){'admission_failed'}elseif($uiLaunchFailed){'ui_launch_failed'}elseif(!$measurable){'harness_failed'}else{$result.status}
      actions=if($result){$result.actions}else{0}
      model_actions=if($result){$result.modelActions}else{0}
      model_progress_actions=if($result){[int]$result.modelProgressActions}else{0}
      qwen_actions=if($ActionModel -match '^qwen' -and $result){$result.modelActions}else{0}
      findings=if($result){$result.findings}else{0}
      errors=if($result -and @($result.errors).Count -gt 0){@($result.errors)}elseif($resourceBlockReason){@($resourceBlockReason)}else{@('No machine-readable verified completion')}
      log=$logFile
    }
    $records.Add($record)
    Write-Output ("{0} #{1}: {2}, status={3}, actions={4}" -f $case.name,$run,$(if($passed){'PASS'}else{'FAIL'}),$record.final_status,$record.actions)
  }
}
$passedCount=@($records | Where-Object {$_.passed}).Count
$resourceBlocked=@($records | Where-Object {$_.final_status -eq 'resource_blocked'}).Count
$admissionFailedCount=@($records | Where-Object {$_.final_status -eq 'admission_failed'}).Count
$uiLaunchFailedCount=@($records | Where-Object {$_.final_status -eq 'ui_launch_failed'}).Count
$harnessFailedCount=@($records | Where-Object {$_.final_status -eq 'harness_failed'}).Count
$executed=@($records | Where-Object {$_.run_started -and $_.final_status -notin @('resource_blocked','admission_failed','ui_launch_failed','harness_failed')}).Count
$failed=$executed-$passedCount
$report=[ordered]@{
  generated_utc=(Get-Date).ToUniversalTime().ToString('o')
  branch=(git -C $root rev-parse --abbrev-ref HEAD)
  commit=(git -C $root rev-parse --short HEAD)
  working_tree_dirty=(@(git -C $root status --porcelain).Count -gt 0)
  scenario=$Scenario;repetitions=$Repetitions
  distinct_sites=@($cases | ForEach-Object {$_.hosts} | Sort-Object -Unique).Count
  action_model=$ActionModel;supervisor_model=$SupervisorModel
  total=$records.Count;executed=$executed;resource_blocked=$resourceBlocked
  passed=$passedCount;failed=$failed
  admission_failed=$admissionFailedCount;ui_launch_failed=$uiLaunchFailedCount;harness_failed=$harnessFailedCount
  executable_sha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $ExecutablePath).Hash.ToLowerInvariant()
  all_passed=($records.Count -gt 0 -and $passedCount -eq $records.Count)
  qualification='Only admitted trials with a machine-readable terminal outcome are measured model runs. Resource, admission, UI and harness failures are separate non-passes. A pass requires independent evidence and confirmed selected-model progress.'
  runs=@($records)
}
New-Item -ItemType Directory -Force (Split-Path -Parent $ReportPath)|Out-Null
$report | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 $ReportPath
Write-Output "REPORT: $ReportPath"
if(-not $report.all_passed){exit 1}
