# Run only on a disposable, clean Windows test VM with the repository harness.
param(
    [Parameter(Mandatory=$true)][string]$Installer,
    [Parameter(Mandatory=$true)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$InstallerSha256,
    [Parameter(Mandatory=$true)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExecutableSha256,
    [switch]$AllowUnsignedCandidate
)
$ErrorActionPreference = 'Stop'
$setup = (Resolve-Path -LiteralPath $Installer).Path
if ((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash -ne $InstallerSha256) { throw 'Installer SHA256 mismatch' }
$regs = @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall')
function ExistingApps {
    @(foreach($reg in $regs) {
        if(Test-Path $reg) {
            Get-ChildItem $reg | ForEach-Object { Get-ItemProperty $_.PSPath } |
                Where-Object { $_.DisplayName -match '^(Browsphere|Ollama)(\s|$)' }
        }
    })
}
if ((ExistingApps).Count -gt 0 -or (Get-Process browsphere-core,ollama -ErrorAction SilentlyContinue) -or (Get-Command ollama.exe -ErrorAction SilentlyContinue) -or (Test-Path (Join-Path $HOME '.ollama')) -or (Test-Path (Join-Path $env:LOCALAPPDATA 'BrowsphereAI'))) {
    throw 'Clean-machine gate: existing Browsphere or Ollama detected; do not install over user data.'
}
$sig = (Get-AuthenticodeSignature -LiteralPath $setup).Status
if ($sig -ne 'Valid' -and !$AllowUnsignedCandidate) { throw "Installer signature is $sig; signed release required." }
Write-Host "Installer signature: $sig; unsigned-candidate override: $AllowUnsignedCandidate"
$root = Join-Path ([IO.Path]::GetTempPath()) ('Browsphere-standard-acceptance-'+[guid]::NewGuid().ToString('N'))
$destination = Join-Path $root 'install'
New-Item -ItemType Directory -Path $root | Out-Null
$uninstalled = $false
try {
    $p = Start-Process -FilePath $setup -ArgumentList "/S /D=$destination" -Wait -PassThru
    if($p.ExitCode -ne 0){throw "Installer exited $($p.ExitCode)"}
    $exe=Join-Path $destination 'browsphere-core.exe'
    if(!(Test-Path $exe -PathType Leaf)){throw 'Installed executable missing'}
    if((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $ExecutableSha256){throw 'Installed executable differs from candidate'}
    Write-Host 'PASS installation and executable identity'
    $listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
    $listener.Start(); $port=$listener.LocalEndpoint.Port; $listener.Stop()
    & powershell.exe -NoProfile -File (Join-Path $PSScriptRoot 'run-lucia-cross-site-live.ps1') -ExecutablePath $exe -CdpPort $port -OnlyCompatibility
    if($LASTEXITCODE -ne 0){throw 'Installed executable real-site compatibility failed'}
    Write-Host 'PASS installed executable real-site compatibility'
} finally {
    $uninstaller=Join-Path $destination 'uninstall.exe'
    if(Test-Path $uninstaller -PathType Leaf){
        $u=Start-Process -FilePath $uninstaller -ArgumentList '/S' -Wait -PassThru
        $uninstalled=$u.ExitCode -eq 0 -and !(Test-Path (Join-Path $destination 'browsphere-core.exe')) -and !((ExistingApps)|Where-Object DisplayName -match '^Browsphere')
    }
    if(!$uninstalled){Write-Warning "Uninstall not verified. Inspect disposable VM path: $root"}
}
if(!$uninstalled){throw 'Uninstall gate failed'}
Write-Host 'PASS uninstall; clean-machine standard installer smoke only. Not model reliability, upgrade, security, or release certification.'
