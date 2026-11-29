param([string]$Root = (Join-Path $PSScriptRoot '..\..\dist\Compact-Candidate\bundled-ai'), [switch]$NoDownload, [ValidateRange(1,5)][int]$MaxAttempts=3)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$runtime=(Resolve-Path (Join-Path $repo 'src-tauri\bundled-ai\runtime\ollama.exe')).Path
$rootPath=[IO.Path]::GetFullPath($Root)
if($rootPath -notlike "$repo\dist\*"){throw 'Refusing model staging outside dist'}
$models=Join-Path $rootPath 'models'; $logs=Join-Path (Split-Path $rootPath -Parent) 'logs'
# Keep diagnostic pull logs outside the distributed runtime/model payload.
New-Item -ItemType Directory -Force $models,$logs | Out-Null
$old=@{}
foreach($name in @('OLLAMA_HOST','OLLAMA_MODELS','OLLAMA_NO_CLOUD','OLLAMA_LLM_LIBRARY')){$old[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
$listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
$listener.Start();$port=$listener.LocalEndpoint.Port;$listener.Stop()
$env:OLLAMA_HOST="127.0.0.1:$port";$env:OLLAMA_MODELS=$models;$env:OLLAMA_NO_CLOUD='1';$env:OLLAMA_LLM_LIBRARY='cpu'
$server=$null
try{
  $server=Start-Process -FilePath $runtime -ArgumentList 'serve' -WorkingDirectory (Split-Path $runtime) -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $logs 'serve.out.log') -RedirectStandardError (Join-Path $logs 'serve.err.log')
  $ready=$false
  for($i=0;$i -lt 60;$i++){if($server.HasExited){throw "Staging Ollama exited: $($server.ExitCode)"};try{$tags=Invoke-RestMethod "http://127.0.0.1:$port/api/tags" -TimeoutSec 2;$ready=$true;break}catch{Start-Sleep -Milliseconds 500}}
  if(!$ready){throw 'Staging Ollama did not start'}
  if(!$NoDownload){
    foreach($tag in @('gemma3:1b','tev1:0.8b','hf.co/ggml-org/SmolVLM2-500M-Video-Instruct-GGUF:Q8_0')){
      $safe=$tag -replace '[^A-Za-z0-9_-]','_'
      Write-Host "Pulling model: $tag"
      $ok=$false
      for($attempt=1;$attempt -le $MaxAttempts;$attempt++){
        $p=Start-Process -FilePath $runtime -ArgumentList @('pull',$tag) -WorkingDirectory (Split-Path $runtime) -Wait -PassThru -RedirectStandardOutput (Join-Path $logs "$safe.$attempt.stdout.log") -RedirectStandardError (Join-Path $logs "$safe.$attempt.stderr.log")
        if($p.ExitCode -eq 0){$ok=$true;break}
        Write-Warning "Model pull $tag attempt $attempt failed with $($p.ExitCode); resumable retry requested"
        if($attempt -lt $MaxAttempts){Start-Sleep -Seconds (3*$attempt)}
      }
      if(!$ok){throw "Model pull failed $tag after $MaxAttempts bounded attempts"}
      Write-Host "PULL_OK $tag"
    }
    & $runtime cp 'hf.co/ggml-org/SmolVLM2-500M-Video-Instruct-GGUF:Q8_0' 'smolvlm2:500m'
    if($LASTEXITCODE -ne 0){throw 'SmolVLM2 alias failed'}
  }
  $tags=Invoke-RestMethod "http://127.0.0.1:$port/api/tags" -TimeoutSec 5
  foreach($tag in @('gemma3:1b','tev1:0.8b','smolvlm2:500m')){if($tag -notin @($tags.models.name)){throw "Model not registered: $tag"}}
  Write-Host 'PASS all three models available'
  # Independently verify the exact downloaded manifests and content-addressed
  # blobs. Ollama's pull success alone is not sufficient release evidence.
  $verified=@{}
  foreach($relativeManifest in @('ollama.com\library\gemma3\1b','ollama.com\library\tev1\0.8b','ollama.com\library\smolvlm2\500m')){
    # Ollama 0.40 writes aliases from "ollama cp" to manifests-v2, not legacy manifests.
    $manifestPath=Join-Path (Join-Path $models 'manifests-v2') $relativeManifest
    if(!(Test-Path -LiteralPath $manifestPath)){throw "Manifest missing $relativeManifest"}
    $manifest=Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    # Tev1's v2 entry is a multi-runner manifest index (llamacpp + mlx),
    # rather than a concrete model layer manifest. Verify its local llama
    # runner-specific legacy manifest and blobs instead of trusting the index.
    if(!$manifest.config -or !@($manifest.layers).Count){
      $legacy=$relativeManifest.Replace('ollama.com','registry.ollama.ai')
      $legacyPath=Join-Path (Join-Path $models 'manifests') $legacy
      if(!(Test-Path -LiteralPath $legacyPath)){throw "Concrete model manifest unavailable: $relativeManifest"}
      $manifest=Get-Content -LiteralPath $legacyPath -Raw | ConvertFrom-Json
    }
    foreach($layer in @($manifest.config)+@($manifest.layers)){
      if($layer.digest -notmatch '^sha256:[0-9a-fA-F]{64}$'){throw "Bad blob digest in $relativeManifest"}
      $blob=Join-Path (Join-Path $models 'blobs') ($layer.digest.Replace(':','-'))
      if($verified.ContainsKey($blob)){continue}
      if(!(Test-Path -LiteralPath $blob)){throw "Missing content-addressed blob $blob"}
      if((Get-Item $blob).Length -ne [long]$layer.size){throw "Model blob size mismatch $blob"}
      $digest=(Get-FileHash $blob -Algorithm SHA256).Hash.ToLowerInvariant()
      if($digest -ne $layer.digest.Substring(7).ToLowerInvariant()){throw "Model blob SHA-256 mismatch $blob"}
      $verified[$blob]=$true
    }
    Write-Host "PASS SHA256 verified manifest: $relativeManifest"
  }
  # Keep private CPU Ollama alongside candidate models, not in the existing
  # published Browsphere Offline distribution.
  $runtimeCopy=Join-Path $rootPath 'runtime'
  New-Item -ItemType Directory -Force $runtimeCopy | Out-Null
  Copy-Item (Join-Path $repo 'src-tauri\bundled-ai\runtime\*') $runtimeCopy -Recurse -Force
  if(!(Test-Path (Join-Path $runtimeCopy 'ollama.exe'))){throw 'Compact runtime copy failed'}
  $total=Get-ChildItem $models -Recurse -File | Measure-Object Length -Sum
  Write-Host "MODEL_BYTES=$($total.Sum)"
  [ordered]@{models=@($tags.models|Where-Object {$_.name -in @('gemma3:1b','tev1:0.8b','smolvlm2:500m')}|Select-Object name,size,digest);total_bytes=$total.Sum;license_gate='Tev1 redistribution license pending'} | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $rootPath 'download-report.json') -Encoding UTF8
}finally{
  if($server -and !$server.HasExited){Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue}
  foreach($name in $old.Keys){[Environment]::SetEnvironmentVariable($name,$old[$name],'Process')}
}
