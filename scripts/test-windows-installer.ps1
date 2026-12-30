param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Report,
    # Allonge les délais dans une VM émulée, sans changer les contrôles.
    [ValidateRange(1, 20)][int]$TimeoutFactor = 1
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if ('host: x86_64-pc-windows-msvc' -cnotin (& rustc --version --verbose)) {
    throw 'Le test Windows exige la chaîne Rust x86-64 MSVC.'
}

$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'fixtures/project-smoke.hellophotons')).Path
$reportPath = [IO.Path]::GetFullPath($Report)
$testDir = Join-Path ([IO.Path]::GetTempPath()) "hellophotons-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $testDir | Out-Null
$installDir = Join-Path $testDir 'application'
$runtimeReport = Join-Path $testDir 'runtime.json'

function Wait-TestProcess($process, [int]$seconds, [string]$operation) {
    if (!$process.WaitForExit($seconds * $TimeoutFactor * 1000)) {
        $process.Kill($true)
        throw "Délai dépassé pendant $operation."
    }
    if ($process.ExitCode -ne 0) {
        throw "$operation a échoué (code $($process.ExitCode))."
    }
}

# NSIS exige /D= en dernier, sans guillemets autour du chemin.
$installerProcess = Start-Process -FilePath $installerPath -ArgumentList "/S /D=$installDir" -PassThru
Wait-TestProcess $installerProcess 180 "l’installation NSIS"
$installed = Join-Path $installDir 'hellophotons.exe'
if (!(Test-Path -LiteralPath $installed -PathType Leaf)) {
    throw "L’exécutable HelloPhotons manque dans le dossier installé."
}

# HKCR regroupe les associations par machine et par utilisateur.
$classes = [Microsoft.Win32.Registry]::ClassesRoot
$progId = $classes.OpenSubKey('.hellophotons').GetValue('')
$command = $classes.OpenSubKey("$progId\shell\open\command").GetValue('')
if (!$command.Contains($installed, [StringComparison]::OrdinalIgnoreCase) -or !$command.Contains('"%1"')) {
    throw "Le projet .hellophotons ne pointe pas vers l’application installée."
}
$document = Join-Path $testDir 'Projet été.hellophotons'
Copy-Item -LiteralPath $fixture -Destination $document
$app = Start-Process -FilePath $installed -WorkingDirectory $installDir -ArgumentList ('"' + $document + '"') -PassThru -Environment @{
    HP_AUTOTEST = $runtimeReport
    HP_UI_ASSOCIATION = '1'
}
Wait-TestProcess $app 90 'la réouverture dans WebView2'

$result = Get-Content -LiteralPath $runtimeReport -Raw -Encoding utf8 | ConvertFrom-Json
$view = $result.reopened.view
if ($result.passed -ne $true -or
    $result.reopened.name -cne 'source-synthetique-absente.fits' -or
    $result.reopened.width -ne 32 -or $result.reopened.height -ne 24 -or $result.reopened.step -ne 7 -or
    $result.reopened.redoAvailable -ne $true -or $result.reopened.stretched -ne $false -or
    ($result.reopened.history -join ',') -cne '1' -or
    $view.fitted -ne $false -or
    $view.center.Count -ne 2 -or
    [Math]::Abs($view.center[0] - 14.25) -ge 0.0001 -or
    [Math]::Abs($view.center[1] - 10.5) -ge 0.0001 -or
    $null -eq $view.split -or
    [Math]::Abs($view.scale - 1.31) -ge 0.0001 -or
    [Math]::Abs($view.split - 0.35) -ge 0.0001 -or
    $view.raw -ne $true -or
    $view.starsAmount -ne 65 -or
    $view.starsSize -ne 80 -or
    $result.afterRedo.stretched -ne $true -or
    ($result.afterRedo.history -join ',') -cne '1,7') {
    $observed = $result | ConvertTo-Json -Depth 20 -Compress
    throw "État inattendu après réouverture du projet synthétique. Rapport obtenu $observed"
}

$summary = [ordered]@{
    installerSha256 = (Get-FileHash -LiteralPath $installerPath).Hash.ToLowerInvariant()
    installedExecutableSha256 = (Get-FileHash -LiteralPath $installed).Hash.ToLowerInvariant()
    runtime = $result
}
$summary | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $reportPath -Encoding utf8
Write-Output 'Installation NSIS, réouverture du projet et rétablissement vérifiés.'
