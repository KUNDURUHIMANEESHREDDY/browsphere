# BrowserGym upstream synthetic benchmark: CI-only, no private desktop browser.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LUCIA_UPSTREAM_AUTONOMY_TEST -ne '1') {
    throw 'Requires disposable GitHub runner and explicit opt-in'
}
$folder = Join-Path $env:RUNNER_TEMP 'lucia-browsergym-ollama'
$archive = Join-Path $folder 'ollama-portable.zip'
$portable = Join-Path $folder 'ollama'
$env:OLLAMA_MODELS = Join-Path $folder 'models'
$env:OLLAMA_HOST = '127.0.0.1:11434'
$env:OLLAMA_NUM_PARALLEL = '1'
$env:OLLAMA_MAX_LOADED_MODELS = '1'
$env:OLLAMA_KEEP_ALIVE = '0'
$env:LUCIA_OLLAMA_MODEL = 'qwen3.5:0.8b'
New-Item -ItemType Directory -Force $folder,$portable,$env:OLLAMA_MODELS | Out-Null
$server = $null
try {
    # Same reviewed portable Ollama source as the existing Browser Use CI comparator.
    $uri = 'https://github.com/ollama/ollama/releases/download/v0.20.2/ollama-windows-amd64.zip'
    Invoke-WebRequest -Uri $uri -OutFile $archive -MaximumRetryCount 2 -RetryIntervalSec 3
    if ((Get-Item $archive).Length -lt 1000000) { throw 'Ollama archive truncated' }
    Expand-Archive -Path $archive -DestinationPath $portable
    $exe = Get-ChildItem $portable -Filter ollama.exe -File -Recurse | Select-Object -First 1 -ExpandProperty FullName
    if (-not $exe) { throw 'Ollama portable executable not found' }
    $server = Start-Process -FilePath $exe -ArgumentList @('serve') -PassThru -RedirectStandardOutput (Join-Path $folder 'ollama-out.log') -RedirectStandardError (Join-Path $folder 'ollama-err.log')
    $ready = $false
    for ($i=0;$i -lt 100;$i++) {
        $server.Refresh()
        if ($server.HasExited) { throw 'Ollama exited before ready' }
        try {
            $catalog = Invoke-RestMethod 'http://127.0.0.1:11434/api/tags' -TimeoutSec 2
            if ($null -ne $catalog.models) { $ready = $true; break }
        } catch {}
        Start-Sleep -Milliseconds 500
    }
    if (-not $ready) { throw 'Ollama did not become ready' }
    & $exe pull 'qwen3.5:0.8b'
    if ($LASTEXITCODE -ne 0) { throw 'Local model pull failed' }
    $models = Invoke-RestMethod 'http://127.0.0.1:11434/api/tags'
    if (-not ($models.models | Where-Object { $_.name -eq 'qwen3.5:0.8b' })) {
        throw 'Requested real Qwen model is unavailable'
    }
    $site = Join-Path $env:RUNNER_TEMP 'miniwob-plusplus\miniwob\html'
    $report = Join-Path $env:RUNNER_TEMP 'lucia-browsergym-comparator.json'
    & python integrations/browsergym-eval/benchmark.py --miniwob-root $site --report $report
    if ($LASTEXITCODE -ne 0) { throw 'Independent BrowserGym model benchmark failed' }
    Write-Host 'UPSTREAM_BROWSERGYM_MODEL_COMPARATOR_6_OF_6_PASS'
} finally {
    if ($server) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue }
}
