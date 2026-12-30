# AURA Nativo: abre o jogo pelo programa nativo (engine\aura.exe). Tudo o que ele grava fica nesta pasta.
# AURA Native: starts the game through the native program (engine\aura.exe). All it writes stays in this folder.
param([switch]$Intro, [switch]$SeriesS, [switch]$Leve)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $PSScriptRoot
$engine = Join-Path $here 'engine'
$exe = Join-Path $engine 'aura.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Motor ausente / Missing engine: $exe" }

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path -LiteralPath $gameFile -PathType Leaf)) { throw 'no game-dir.txt: run bin\configure.cmd first' }
$gameDir = ([string](Get-Content -LiteralPath $gameFile -Encoding UTF8 -TotalCount 1)).Trim().Trim('"')
if (-not $gameDir) { throw 'game-dir.txt vazio / empty. Abra / Run bin\configure.cmd.' }
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path -LiteralPath $title -PathType Leaf)) { throw "no game at ${title}: run bin\configure.cmd again" }

# As teclas escolhidas no launcher chegam pelo nome antigo. O resto do ambiente antigo nao vale aqui.
$bindings = $env:LARP_MNK_BINDINGS
if (-not $bindings) { $bindings = Join-Path $engine 'bindings.ini' }
Get-ChildItem env:LARP_*, env:DARNER_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
if (Test-Path -LiteralPath $bindings) { $env:DARNER_MNK_BINDINGS = $bindings }

# O menu do jogo fala o idioma escolhido no launcher (sem o launcher: o do Windows, ou o do proprio menu).
$prefs = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Aura Launcher\Beta1\config.json'
if (Test-Path -LiteralPath $prefs -PathType Leaf) {
    $tags = @{ pt = 'pt-BR'; en = 'en'; es = 'es'; zh = 'zh-CN'; ru = 'ru'; tr = 'tr' }
    try { $lang = [string](Get-Content -LiteralPath $prefs -Raw -Encoding UTF8 | ConvertFrom-Json).lang } catch { $lang = '' }
    if ($lang -and $tags.ContainsKey($lang)) { $env:DARNER_LANGUAGE = $tags[$lang] }
}
$env:AURA_STAYS = '1'               # aura.exe fica aberto junto com o jogo: e por ele que o launcher acompanha
$env:DARNER_UPDATE_CHECK = '0'      # uma versao do Darner por cima apagaria o que e da AURA
$env:DARNER_GAME_DIR = $gameDir
$env:DARNER_HOME = $here
$env:DARNER_DATA_DIR = Join-Path $here 'data'
$env:DARNER_CACHE_DIR = Join-Path $here 'cache'
$env:DARNER_MODS_DIR = Join-Path $here 'mods'
$env:DARNER_DLSS_PATH = Join-Path $engine 'dlss'
$env:DARNER_FSR_PATH = Join-Path $engine 'fsr'
if (-not $Intro) { $env:DARNER_SKIP_INTRO = '1' }

# Pipelines antes de jogar: metade das threads, no maximo 8, para o PC seguir utilizavel.
$opt = @{ stream_budget = 'default'; pipeline_workers = 'auto' }
$ini = Join-Path $here 'options.ini'
if (Test-Path -LiteralPath $ini -PathType Leaf) {
    foreach ($line in Get-Content -LiteralPath $ini) {
        $k, $v = ($line -replace '[;#].*$', '') -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
        if ($v -and $opt.ContainsKey($k)) { $opt[$k] = $v }
    }
}
$workers = 0
if (-not [int]::TryParse($opt['pipeline_workers'], [ref]$workers) -or $workers -lt 1) { $workers = [Math]::Max(2, [Math]::Min(8, [int]([Environment]::ProcessorCount / 2))) }
$env:DARNER_PRELOAD_JOBS = "$workers"
if ($opt['stream_budget'] -ne 'default') { $env:DARNER_STREAM_BUDGET_MB = $opt['stream_budget'] }

$logs = Join-Path $here 'logs'
foreach ($dir in $env:DARNER_DATA_DIR, $env:DARNER_CACHE_DIR, $logs) { [void][IO.Directory]::CreateDirectory($dir) }
$log = Join-Path $logs 'play.log'
$old = Join-Path $logs 'old'
[void][IO.Directory]::CreateDirectory($old)
if ((Test-Path -LiteralPath $log) -and (Get-Item -LiteralPath $log).Length) {
    Copy-Item -LiteralPath $log -Destination (Join-Path $old ("play-{0:yyyyMMdd-HHmmss}.log" -f (Get-Item -LiteralPath $log).LastWriteTime)) -Force
}
$run = @('run', "`"$title`"")
if ($SeriesS) { $run += @('--console', 'series-s') }
Write-Host "AURA Nativo - jogo: $title"
Write-Host "pipelines: $workers trabalhadores / workers. log: $log"
$p = Start-Process -FilePath $exe -WorkingDirectory $engine -ArgumentList $run -NoNewWindow -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
if (Test-Path -LiteralPath "$log.err") { Get-Content -LiteralPath "$log.err" | Add-Content -LiteralPath $log; Remove-Item -LiteralPath "$log.err" }
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
