# Correção de iluminação / sombras / reflexos no soft-RT (GPUs sem RT por hardware)

Este documento explica a correção aplicada no branch `fix/soft-rt-lighting-shadows-reflections` do AURA ao rodar em GPUs sem ray tracing por hardware (DXR tier 1.0 / GTX 16, modo `LARP_SOFT_RT`).

## Problema (o que aparecia no jogo)

Em GPUs sem RT por hardware, a iluminação ficava quebrada:
- O cenário/mundo ficava muito escuro ou azul/preto, enquanto o personagem ficava superclaro/estourado (efeito "lanterna/farol"), principalmente em áreas escuras e interiores.
- Sombras lavadas, cinza/frio, com aspecto metálico, às vezes parecendo "presas" na mesma direção.
- Reflexos corrompidos (verde/rosa/magenta) em carros, superfícies e pontos de água/poças no chão.
- Em interiores: pequenos blocos retangulares em grade de tela (~tamanho de tile) sobre cenário e personagem, além de áreas escuras com pontos estourados.

## Causas (confirmadas por log/comportamento em runtime)

1. **5 shaders compute não traduziam no conversor GFX10 do AURA.**
   - Hashes: `0e64f14fae060d04`, `07c93bfb77fecebb`, `002e93a6cc2aa355`, `96ccb14ef981fd85`, `dbdbf36298727135`.
   - Erro: `descriptor read only as data is not supported` / `a descriptor's address or format read as data` (família de compute de luz/structure-view por tile, tabela de descritores em X).
   - Resultado: o dispatch era descartado => tiles de iluminação/sombra não preenchidos, deixando os blocos em grade nos interiores.

2. **Luz indireta (GI) do soft-RT desligada no launcher.**
   - Neste engine a iluminação indireta sem RT é feita pelo `ambient_rdna1`, controlado por `LARP_RDNA1_AMBIENT` (radiancia da cena, ar volumetrico, reflexo que erra, AO por profundidade). Ele não estava definido => interiores pretos, reflexos estourando em branco e partículas/vidros virando pontinhos brancos.
   - As variáveis antigas `LARP_AMBIENT*` não têm efeito neste engine.

3. **Stub neutro do Primary Gather forçado** (`LARP_SOFT_RT_PRIMARY_GATHER_NEUTRAL=1`).
   - Substituía o `Primary_GatherVBuffer_WithFar` e quebrava a coleta de iluminação do cenário ("mundo escuro + personagem estourado").

4. **Miss program de reflexo descartado quando o RT está desligado.**
   - Log: `reflections' miss program left out for opaque surfaces: ray tracing off (LARP_RAYMISS_KEEP=1 runs it)`.
   - `LARP_RAYMISS_KEEP=1` mantém o miss ativo. Valores inválidos em `reflection_quality`/`mirror_quality`/`ssro_sample_count` eram ignorados pelo AURA (`off`/`0`), então use valores válidos (`low`, `1`, ...).

## O que esta correção muda

### Engine (`crates/larp-shader/src/emit/lower.rs`)

- `descriptor_data`: no retry `MEASURED`, um descritor de 4 dwords (buffer/structure view) lido como dados passa a ser exposto como view de buffer crua (`props (11, 0)`), em vez de falhar com `ONLY_DATA`. Os dwords de tamanho/endereço que o host consegue reconstruir são preenchidos; os demais recebem valores seguros.
- `mask_dword`: no retry `MEASURED`, uma lane mask que carrega lanes fora do EXEC deixa de recusar a tradução (best-effort com o ballot das lanes ativas). Fora do retry o comportamento estrito continua.
- Resultado: os 5 hashes traduzem. `cargo test -p larp-shader --lib`: 83 testes passando.

### Launcher (`distro/AURA/bin/launch-aura.ps1`)

- Liga a GI dinâmica: `LARP_RDNA1_AMBIENT=0.85`, `LARP_RDNA1_AMBIENT_AIR=1.5`, `LARP_RDNA1_AMBIENT_ALPHA=1.0`, `LARP_RDNA1_AMBIENT_REFLECT=1.0` (o 1.0 segura o estouro de brilho ao mexer a câmera).
- `-NoAmbient` desliga a GI para diagnóstico.
- Mantém `LARP_RAYMISS_KEEP=1` e os switches de diagnóstico (`-Leve`, `-GatherNeutral`, `-NoVoxels`).

## Configurações recomendadas (valores válidos)

Em `data/7952987A/settings.ini` (AURA/F10):
- `upscaler = fsr` (`xess` não é um valor válido de upscaler neste engine; `dlss` não roda em GTX 16)
- `frame_generator = xess` (XeSS frame generation funciona)
- `reflection_quality = low`, `mirror_quality = low`, `ssro_sample_count = 1`
- `reflex = on` (latência)

## Como validar

1. Iniciar e esperar a compilação de shaders terminar (o cache aquecido evita recompilar depois).
2. Comparar os mesmos pontos em interior/exterior/garagem: interiores devem ficar iluminados sem blocos em grade.
3. Confirmar no log que não aparece mais `does not translate` para os 5 hashes nem o warning do miss de reflexo.

## Limitação restante

- A lane mask fora do EXEC é aproximada no retry `MEASURED` (ballot das lanes ativas): em casos raros o valor pode divergir das lanes que não estão rodando. Se um artefato aparecer, ele é o primeiro lugar a investigar.
- LOD de sombras em distância pode oscilar um pouco; é ajustável por `directional_shadow_quality`/`local_shadow_quality`.
