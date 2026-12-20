# Cache aquecido de shaders/pipelines (sem recompilar toda hora)

## Problema

O AURA compila shaders e pipelines na primeira execucao - e recompila depois de atualizar o engine, limpar o cache ou trocar o driver. Numa GTX 16 isso leva minutos, com travadas e quedas de FPS enquanto compila durante o jogo. Sessoes interrompidas no meio da compilacao tambem deixavam um cache parcial, que podia gerar artefatos (blocos em grade, sombras ausentes).

## Solucao

O launcher (`distro/AURA/bin/launch-aura.ps1`) mantem um snapshot do cache compilado em `cache-warm\` (ao lado do `cache\`):

- **Ao abrir**: se `cache\shaders` estiver vazio/incompleto e existir um snapshot valido, restaura `shaders` e `pipelines` antes de iniciar o jogo (copia multithread com `robocopy /MT:16`).
- **Ao sair**: se o jogo terminou normalmente (codigo 0), salva o cache atual no snapshot.

## Seguranca

- O snapshot so e restaurado se tiver `complete.txt` (escrito apenas ao final de um salvamento completo).
- Cache de sessao interrompida nunca e salvo: shader compilado pela metade podia gerar artefatos.
- O engine valida as entradas do cache; o que nao bater e recompilado normalmente.
- Nao mexe em renderizacao, saves ou configuracoes.

## Ganho

Depois da primeira compilacao completa, reaberturas e atualizacoes do engine deixam de recompilar tudo: a abertura restaura o snapshot (segundos) em vez de compilar (minutos). O tempo de loading cai junto.
