# AURA: abre o jogo com o motor AURA e o ray tracing em software (sem preto/branco nas GTX 16).
# Motor e runtimes em engine\, cache em cache-aura\, saves e settings.ini (F10) em data\, log em logs\play.log.
param(
    [switch]$Intro,
    [switch]$SeriesS,
    [switch]$Leve,
    [switch]$GatherNeutral,
    [switch]$NoAmbient,
    [switch]$NoVoxels
)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin
$engine = Join-Path $here 'engine'
$exe = Join-Path $engine 'aura.exe'
if (-not (Test-Path $exe)) { throw "motor nao encontrado: $exe" }

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: run bin\configure.cmd first' }
$gameDir = (Get-Content $gameFile -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: run bin\configure.cmd again" }

# options.ini: frame_rate e stream_budget (os mesmos do larp)
$ini = Join-Path $here 'options.ini'
$opt = @{ frame_rate = '60'; stream_budget = 'default'; dyn_lod = '15,19,0.6,0.8'; voxel_grid = 'auto' }
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        $t = ($line -replace '[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
        if ($null -ne $v -and $opt.ContainsKey($k)) { $opt[$k] = $v }
    }
}

Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_GAME_DIR = $gameDir
$env:LARP_CACHE_DIR = Join-Path $here 'cache-aura'
$env:LARP_DATA_DIR = Join-Path $here 'data'
# Mods (.dll/.asi) na pasta mods daqui, a mesma que o Aura Launcher cria e abre
$env:LARP_MODS_DIR = Join-Path $here 'mods'
$env:LARP_FRAME_RATE = $opt['frame_rate']
# --- Runtimes do motor (sem eles o FSR nao carrega e o jogo roda sem upscaler)
$env:LARP_DLSS_PATH = Join-Path $engine 'dlss'
$env:LARP_FSR_PATH = Join-Path $engine 'fsr'
$env:LARP_XESS_PATH = Join-Path $engine 'xess'
$env:LARP_STREAMLINE_DIR = Join-Path $engine 'streamline'
$env:LARP_SHADER_REPLACE = Join-Path $engine 'shader-replace'

# --- Ray tracing em software (GTX 16 nao tem RT): imagem certa, sem preto/branco.
#     -Leve: pula os passes de RT (mais FPS, mas volta parte do preto/branco).
if ($Leve) { $modeName = 'leve' } else { $modeName = 'completo'; $env:LARP_SOFT_RT = '1' }
# Stub neutro do Primary_GatherVBuffer_WithFar: desativado por padrao porque pode quebrar a
# iluminacao do cenario (personagem estourado/ambiente preto, sombras fixas). Para reativar
# (remove granulado branco em janelas/interiores, mas pode causar artefato), use: -GatherNeutral
if (-not $Leve -and $GatherNeutral) { $env:LARP_SOFT_RT_PRIMARY_GATHER_NEUTRAL = '1' }
$env:LARP_SOFT_RT_MISS = '1'
# Sem RT por hardware o miss de reflexo era descartado e deixava reflexos corrompidos (verde/rosa).
# O log sugere LARP_RAYMISS_KEEP=1 para manter o miss program ativo como fallback.
$env:LARP_RAYMISS_KEEP = '1'
# --- Luz sem RT (do Darner, por TrustNo1): luz estimada pela propria imagem, nevoa limitada,
#     reflexo sem ceu dentro de casa, luz nos espelhos.
#     Ajuste: fallback LIGADO em nivel baixo e NEUTRO (sem ceu/specular/fill) para nao deixar
#     interiores pretos/"sol estourado + fog" quando o ambient e totalmente desligado, mas sem
#     voltar o tom cinza/metalico nas sombras. SKY/SPECULAR/FILL/MIRROR = 0 (causavam lavagem).
#     Diagnostico: -NoAmbient desliga (pode gerar quadrados/artefatos em interiores).
if ($NoAmbient) { $ambientLevel = '0.0'; $ambientAlpha = '0' } else { $ambientLevel = '0.10'; $ambientAlpha = '1' }
$env:LARP_AMBIENT = $ambientLevel
$env:LARP_AMBIENT_AIR = '0.0'
$env:LARP_AMBIENT_ALPHA = $ambientAlpha
$env:LARP_MIRROR_AMBIENT = '0'
$env:LARP_AMBIENT_SPECULAR = '0'
$env:LARP_AMBIENT_SPECULAR_FILL = '0'
$env:LARP_AMBIENT_SKY = '0.0'
# Sem contorno verde ou arco-iris no mato perto da agua
$env:LARP_AMBIENT_CHROMA_SCRUB = '1'
# --- Grade da cena: sombras do sol nos interiores, ceu na sombra da rua, minimo de luz nos quartos.
#     Ligada em todos os processadores; ate 12 threads o motor usa uma versao mais leve. voxel_grid = off desliga
$grid = $opt['voxel_grid']
if ($NoVoxels) { $grid = 'off' }
if ($grid -ne 'off') { $env:LARP_SOFT_RT_VOXELS = '1' } else { $env:LARP_RT_PROXY = '0' }
# --- Distancia de detalhe automatica (meta 15-19 fps, entre 0.6 e 0.8)
$env:LARP_DYN_LOD = $opt['dyn_lod']
# --- Streaming: figurantes ficam com o orcamento do jogo; texturas mantidas 64 MB
$env:LARP_STREAM_KEEP_SMALL = '128'
$env:LARP_KEPT_MIPS_MB = '64'
# --- Pipelines: 8 trabalhadores durante o jogo (12 enchia a RAM de 16 GB e o Windows ia pro disco)
$env:LARP_PIPELINE_WORKERS = '8'
$env:LARP_COMPILE_RAM_LOW_MB = '1024'
# --- Cache de leitura do jogo limitado a 20 GB no disco (antes podia crescer ate 256 GB)
$env:LARP_DSTORAGE_CACHE_GB = '20'

# --- Memoria: RAM + arquivo de paginacao abaixo de 32 GB fecha o jogo ou deixa texturas sem carregar.
try {
    $os = Get-CimInstance Win32_OperatingSystem
    $commitGb = [math]::Round($os.TotalVirtualMemorySize / 1MB)
    if ($commitGb -lt 32) {
        Write-Warning ("AURA: RAM + arquivo de paginacao = $commitGb GB. O jogo precisa de 32 GB ou mais (40 recomendado): " +
            "aumente o arquivo de paginacao (Sistema > Sobre > Configuracoes avancadas > Desempenho > Memoria virtual). " +
            "RAM + page file = $commitGb GB; the game needs 32 GB or more (40 recommended): raise the page file.")
    }
} catch { }


$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
Set-Location $engine

$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') }
if ($opt['stream_budget'] -ne 'default') { $args_ += @('--stream-budget', $opt['stream_budget']) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "AURA ($modeName) - jogo: $title"
Write-Host "options.ini: $($opt['frame_rate']) fps, stream budget $($opt['stream_budget'])"
Write-Host "log: $log"
$p = Start-Process -FilePath $exe -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
try { $p.PriorityClass = [System.Diagnostics.ProcessPriorityClass]::Normal } catch { }
$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
$old = Join-Path $logs 'old'
New-Item -ItemType Directory -Force $old | Out-Null
Copy-Item -LiteralPath $log -Destination (Join-Path $old ("play-$modeName-" + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.log'))
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
