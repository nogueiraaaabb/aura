# AURA

> **(LEMBRANDO QUE ESTA BUILD FOI TESTADA E FEITA DIRETAMENTE PARA MEU PC "GTX1660 6GB, 16RAM, WIN10, DRIVER 621.57 E XEON E5 2640 V3)**
> **(E CASO TENHA CONFIGURAÇÕES PRONTA NO SETTINGS.INI FORAM FEITAS TOTALMENTE PARA MINHA CONFIGURAÇÃO)**
>
> **(NOTE: THIS BUILD WAS TESTED AND MADE FOR MY PC: GTX 1660 6GB, 16 GB RAM, WIN10, DRIVER 621.57, XEON E5-2640 V3)**
> **(ANY READY-MADE SETTINGS IN SETTINGS.INI WERE MADE ENTIRELY FOR MY CONFIGURATION)**

> ⚠️ **SOMENTE PLACAS NVIDIA.** Placas AMD (ex.: RX 580) não funciona: o jogo fecha logo na abertura.
> 
> ⚠️ **NVIDIA CARDS ONLY.** AMD (e.g. RX 580) card do not work: the game closes right at start.

**AURA** is a fork of [larp](https://github.com/larpcity/larp), the Xbox Series to Windows Direct3D 12 compatibility layer, with additions from other community projects (see Credits). It is made for **NVIDIA GeForce GTX 16 series** cards (DXR tier 1.0, no hardware ray tracing).

**AURA** é um fork do [larp](https://github.com/larpcity/larp), a camada de compatibilidade Xbox Series → Windows Direct3D 12, com complementos de outros projetos da comunidade (veja Créditos). Ele é feito para placas **NVIDIA GeForce GTX série 16** (DXR 1.0, sem ray tracing por hardware).

> AURA contains **no game files, code or assets**, and **no shader or pipeline cache**: each PC builds its own on the first start. / O AURA **não contém arquivos, código nem conteúdo do jogo**, nem **cache de shaders ou pipelines**: cada PC compila o seu na primeira abertura.

---

## English

### What AURA changes

| Area | What it does |
|---|---|
| Software ray tracing | Opt-in `LARP_SOFT_RT=1`: leaves the title's BVH builder and structures in title memory, and translates BVH node tests to ordinary DXIL (no DXR required). `LARP_SOFT_RT_MISS=1` is an explicit all-miss diagnostic fallback, not real tracing |
| Interior lighting without RT | Ambient light for interiors; a sunlit window no longer floods a room, less indoor haze |
| Frame pacing | 20 real fps on an exact grid with even pacing (a late frame never shortens the next). Frame generation is included but off for now (stability first) |
| Dynamic detail distance | Object detail distance follows the real frame rate to hold 20 fps |
| Stable FPS over long sessions | On cards under 10 GB, the memory holding the game's render targets is kept on the card, so FPS no longer collapses after 15–90 minutes |
| NVIDIA crash fix | `aura.cmd` checks the NVIDIA shader heap and sets it to 1024 MiB (asks for administrator once; prevents `0x887A0005`) |
| Load/save crash fix | While the game holds play for streaming (load, save, cutscene) with its streaming memory full, memory is lent instead of refused (no `0x80000003` crash, no stuck screen after Save game) |

### Install
1. Download `AURA-v*-windows-FULL.zip` from Releases.
2. Extract the whole zip to a folder of yours (do not run files from inside WinRAR).
3. Run `configure.cmd` and type the path of the folder with **`game_scarlett_master.exe`**.
4. NVIDIA shader heap (prevents the `0x887A0005` crash): `aura.cmd` checks it and, if needed, asks for administrator once. Or right click `fix-nvidia-crash-ADMIN.cmd` → *Run as administrator*.
5. If you already played with another larp: copy `data\7952987A\saves` from the old folder to `AURA\data\7952987A\saves`. Do not copy the `cache` folder.
6. Open `aura.cmd`. On the first start the game compiles pipelines and shaders for your card (slow, once). Do not close the game before the counter reaches 100%.
7. OPTIONAL: there is a save in the `save-pronto` folder for anyone with no save or who wants to skip the prologue. Copy `save-pronto\0009000000000001` into `AURA\data\7952987A\saves` (close the game first; back up your own save if you have one).

---

## Português (Brasil)

### O que o AURA muda

| Área | O que faz |
|---|---|
| Ray tracing em software | Opcional com `LARP_SOFT_RT=1`: mantém o construtor BVH e as estruturas do título na memória do jogo, traduzindo os testes dos nós BVH para DXIL comum (sem DXR). `LARP_SOFT_RT_MISS=1` força todos os raios a falharem como diagnóstico |
| Luz de interiores sem RT | Luz ambiente nos interiores; janela ao sol não estoura mais a sala, menos névoa dentro de casa |
| Ritmo de frames | 20 fps reais numa grade exata com ritmo uniforme (um frame atrasado não encurta o próximo). A geração de frames vem incluída mas desligada por enquanto (primeiro estabilizar) |
| Distância de detalhe dinâmica | A distância de detalhe dos objetos acompanha o FPS real para segurar 20 fps |
| FPS estável em sessões longas | Em placas com menos de 10 GB, a memória dos alvos de renderização do jogo fica presa na placa, e o FPS não despenca mais depois de 15–90 minutos |
| Correção de crash NVIDIA | O `aura.cmd` confere o heap de shaders da NVIDIA e coloca em 1024 MiB (pede administrador uma vez; evita o `0x887A0005`) |
| Correção do crash ao carregar/salvar | Quando o jogo segura a partida para carregar o mundo (carregar, salvar, cutscene) com a memória de streaming cheia, a memória é emprestada em vez de recusada (sem crash `0x80000003`, sem tela travada depois de Salvar jogo) |

### Instalação
1. Baixe `AURA-v*-windows-FULL.zip` em Releases.
2. Extraia o zip inteiro numa pasta sua (não abra os arquivos de dentro do WinRAR).
3. Rode o `configure.cmd` e digite o caminho da pasta onde está o **`game_scarlett_master.exe`**.
4. Heap de shaders da NVIDIA (evita o crash `0x887A0005`): o `aura.cmd` confere e, se precisar, pede administrador uma vez. Ou botão direito em `fix-nvidia-crash-ADMIN.cmd` → *Executar como administrador*.
5. Se você já jogava por outro larp: copie a pasta `data\7952987A\saves` da pasta antiga para `AURA\data\7952987A\saves`. Não copie a pasta `cache`.
6. Abra o `aura.cmd`. Na primeira abertura o jogo compila as pipelines e os shaders para a sua placa (demora, e acontece uma vez só). Não feche o jogo enquanto o contador não chegar a 100%.
7. OPCIONAL: deixei um save na pasta `save-pronto` para quem não tiver save ou não quiser jogar o prólogo. Copie a pasta `save-pronto\0009000000000001` para `AURA\data\7952987A\saves` (feche o jogo antes; se já tiver um save seu, faça backup dele).

---

## Credits / Créditos

AURA is GPL-3.0-or-later, like the projects it is built from. / O AURA é GPL-3.0-ou-posterior, como os projetos de que é feito.

- **[larpcity/larp](https://github.com/larpcity/larp)** — the base (larp 1.3.0) and the render-target residency fix (v1.3.1-rc.2). Upstream README: [`docs/README-larpcity.md`](docs/README-larpcity.md).
- **[Fall3D2/Larp-Fall](https://github.com/Fall3D2/Larp-Fall)** v3.0.0 — ambient lighting without RT and the frame generation integration.
- **MrEikka / [jaxe](https://git.gtahub.st/MrEikka/jaxe)** — origin of the frame generation code.
- **port-gellhorn** — CPU instruction patches and audio decode thread.
- **[ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp)**, **[skuza-oss/vodka](https://github.com/skuza-oss/vodka)**, **[Androtim/MiniXS](https://github.com/Androtim/MiniXS)**, **[shadder6/SHADDER](https://github.com/shadder6/SHADDER)**, **[SpaYco/OceanDrive](https://oceanport.site/SpaYco/OceanDrive)**, **[gamingwithhomie69/larpcity](https://git.gtahub.st/gamingwithhomie69/larpcity)** — studied for pacing, memory and NVIDIA fixes.

AURA is not affiliated with any of the projects above. / O AURA não tem vínculo com nenhum dos projetos acima.

## License / Licença
[GPL-3.0-or-later](LICENSE).

## GTX 970 / Maxwell 2.0 compatibility status

The experimental `gtx970-software-raytracing` branch now has a software-RT routing fix:
with `LARP_SOFT_RT=1`, it leaves the title's original `XboxBvhBuilder` and BVH data
in title memory, and keeps the translated `image_bvh_intersect_ray` /
`image_bvh64_intersect_ray` node tests instead of substituting host-DXR ray queries.
`LARP_SOFT_RT_MISS=1` still deliberately forces every ray to miss and is a diagnostic
fallback, not real tracing.

This software-RT path has **not** yet been compiled or verified on a physical GTX 970.
The branch still requires host `SV_Barycentrics` and D3D12 mesh shaders at shader model
6.6. There is no compute-based mesh/amplification-shader or barycentric fallback yet, and
the translated shader/binding path is built around newer D3D12 shader capabilities.
`LARP_SOFT_RT=1` does not bypass those requirements. Consequently, this branch is
**not yet a working GTX 970 build**. Do not remove the capability check until the
compute fallback is implemented and validated; doing so would only turn a clear startup
error into pipeline-creation or draw failures.

The target design for mesh-shader emulation is to lower mesh/task work to compute,
write bounded vertex/index and indirect-argument buffers, then issue conventional
indexed/indirect draws while preserving group barriers, payloads, culling, output limits,
and per-primitive data. This is not implemented yet.
