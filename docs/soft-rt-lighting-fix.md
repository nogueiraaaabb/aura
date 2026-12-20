# Correção de iluminação / sombras / reflexos no soft-RT (GPUs sem RT por hardware)

Este documento explica a correção aplicada no branch `fix/soft-rt-lighting-shadows-reflections` do AURA ao rodar em GPUs sem ray tracing por hardware (DXR tier 1.0 / GTX 16, modo `LARP_SOFT_RT`).

## Problema (o que aparecia no jogo)

Em GPUs sem RT por hardware, a iluminação ficava quebrada:
- O cenário/mundo ficava muito escuro ou azul/preto, enquanto o personagem ficava superclaro/estourado (efeito "lanterna/farol"), principalmente em áreas escuras e interiores.
- Sombras lavadas, cinza/frio, com aspecto metálico, às vezes parecendo "presas" na mesma direção.
- Reflexos corrompidos (verde/rosa/magenta) em carros, superfícies e pontos de água/poças no chão.
- Em interiores: pequenos blocos retangulares em grade de tela (~tamanho de tile) sobre cenário e personagem, além de áreas escuras com pontos estourados.

## Causas (confirmadas por log/comportamento em runtime)

1. **Stub neutro do Primary Gather forçado** (`LARP_SOFT_RT_PRIMARY_GATHER_NEUTRAL=1`).
   - A intenção era remover granulado branco em interiores, mas o stub neutro substituía o `Primary_GatherVBuffer_WithFar` e quebrava a coleta de iluminação do cenário, causando o contraste "mundo escuro + personagem estourado".

2. **Fallback de ambiente forte/tingido** (`LARP_AMBIENT`, `LARP_AMBIENT_SKY`, `LARP_AMBIENT_SPECULAR`, `LARP_AMBIENT_SPECULAR_FILL`, `LARP_MIRROR_AMBIENT`).
   - O fallback por software preenchia as sombras com luz cinza/fria e estourava o personagem, gerando o aspecto metálico/lavado nas sombras.

3. **Miss program de reflexo descartado quando o RT está desligado**.
   - Log: `reflections' miss program left out for opaque surfaces: ray tracing off (LARP_RAYMISS_KEEP=1 runs it)`.
   - Sem RT por hardware e com o miss program descartado, os passes de reflexo geravam saída inválida/corrompida (verde/rosa).
   - Além disso, valores inválidos eram ignorados pelo AURA (`reflection_quality`/`mirror_quality` aceitam `default,low,medium,high,ultra`; `ssro_sample_count` aceita `default,1,2,4,8` — `off/0` eram ignorados), então os reflexos não estavam sendo desativados de verdade.

4. **5 shaders compute não traduzem no conversor GFX10 do AURA (limitação do engine).**
   - Hashes: `0e64f14fae060d04`, `07c93bfb77fecebb`, `002e93a6cc2aa355`, `96ccb14ef981fd85`, `dbdbf36298727135`.
   - Erro: `descriptor read only as data is not supported` (mesma família de compute de luz/structure-view por tile, `group-base` em X).
   - Resultado: dispatch descartado => alguns tiles de iluminação/sombra não são preenchidos, deixando blocos em grade nos interiores. Isso não é totalmente corrigível por config/DXC sem suporte no conversor/engine ou replacements compatíveis.

## O que esta correção muda

Arquivo: `distro/AURA/bin/launch-aura.ps1`

- Desativa `LARP_SOFT_RT_PRIMARY_GATHER_NEUTRAL` por padrão (adiciona a flag `-GatherNeutral` para reativar só em diagnóstico de granulado).
- Define um fallback de ambiente neutro/baixo (evita o cenário preto sem lavar as sombras): `LARP_AMBIENT=0.10`, `LARP_AMBIENT_ALPHA=1`, mantendo `LARP_AMBIENT_AIR/SKY/SPECULAR/SPECULAR_FILL/MIRROR_AMBIENT=0`.
- Ativa `LARP_RAYMISS_KEEP=1` para manter o miss program de reflexo ativo quando o RT está desligado.
- Adiciona switches de diagnóstico: `-Leve` (pula passes de soft-RT), `-NoAmbient` (desliga fallback ambient), `-NoVoxels` (desliga grade de voxels), `-GatherNeutral`.

## Configurações recomendadas (valores válidos)

Em `data/7952987A/settings.ini` (AURA/F10):
- `reflection_quality = low`
- `mirror_quality = low`
- `ssro_sample_count = 1`
- `frame_generation = off` para diagnóstico (o menu pode reativar)
- `upscaler = xess`, `upscaler_mode = quality`, `taa = 3`

## Como validar

1. Iniciar com FG desligado e esperar a compilação de shaders terminar.
2. Comparar os mesmos pontos em interior/exterior/garagem.
3. Confirmar no log que não houve reativação `frame_generation ... -> 2x` (a menos que intencional) e que não aparece o warning do miss de reflexo.
4. Se aparecer granulado branco em interiores, testar `-GatherNeutral`; se a iluminação quebrar, reverter.

## Limitação restante

Os 5 shaders compute de luz/structure-view por tile acima ainda podem deixar pequenos artefatos em grade nos interiores até que o conversor do AURA suporte esse padrão de descritor, ou até que sejam fornecidos replacements compatíveis.
