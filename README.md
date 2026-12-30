# AURA

> **Baixar / Download:** NVIDIA GTX 16 / RTX: [AURA v2.0.0](https://github.com/nogueiraaaabb/aura/releases/tag/v2.0.0) · AMD RX 6000+: [AURA AMD v2.0.0](https://github.com/nogueiraaaabb/aura/releases/tag/v2.0.0-amd)
>
> **Sem suporte / Not supported:** GTX 10xx, RX 580 / RX 570, RX 5000, Vega, processadores sem AVX2 / CPUs without AVX2.
>
> **Código / Source:** o da v2.0.0 fica no branch [`aura-2.0.0`](https://github.com/nogueiraaaabb/aura/tree/aura-2.0.0); os arquivos deste branch são de uma versão anterior. / The v2.0.0 source is in the [`aura-2.0.0`](https://github.com/nogueiraaaabb/aura/tree/aura-2.0.0) branch; the files in this branch are from an earlier version.

**AURA** é um programa de compatibilidade que transforma o jogo de Xbox Series que você já tem em um programa nativo de Windows.

**AURA** is a compatibility tool that turns the Xbox Series game you already own into a native Windows program.

> O AURA **não contém arquivos, código nem conteúdo do jogo**: você precisa da sua própria cópia. / AURA contains **no game files, code or assets**: you need your own copy.

---

## Português (Brasil)

### O que tem na 2.0.0

| Área | O que faz |
|---|---|
| Modo nativo | O jogo roda como um programa do Windows, montado na primeira abertura a partir dos arquivos da sua cópia |
| Menu F10 | Visual do Aura Launcher, no idioma escolhido nele |
| Painel F9 | No gráfico, cada travada aparece na cor do que a causou; **Last hitch** diz qual foi e quanto durou |
| Upscaler | FSR ou OptiScaler em qualquer placa suportada; DLSS nas RTX |
| Geração de quadros | FSR, Intel XeSS, MVFG (2x a 6x, sem baixar nada) ou ANR FG (2x, baixado pelo launcher); DLSS nas RTX 40 e 50 |
| Correção de crash NVIDIA | Coloca o heap de shaders em 1024 MiB, para placas de 6 a 10 GB |

### Requisitos
- NVIDIA GTX 16xx / RTX ou AMD RX 6000 ou mais nova.
- Processador com AVX2 e Windows 10 1909 ou mais novo.
- RAM mais arquivo de paginação somando 32 GB ou mais, e uns 10 GB livres na pasta do AURA.
- A sua própria cópia do jogo, versão 1.0.2.1 (Xbox Series).

### Instalação
1. Baixe o zip da sua placa em [Releases](https://github.com/nogueiraaaabb/aura/releases) e extraia tudo numa pasta nova. Não extraia por cima de versão antiga.
2. Vem de outra versão: copie a pasta `saves`, que fica em `data\7952987A`, para o mesmo lugar na pasta nova.
3. Abra o **`Aura Launcher.exe`** e confira os **Requisitos do PC**.
4. Em **Instalações**, escolha o **`game_scarlett_master.exe`** do seu jogo e clique em **Aplicar configurações**.
5. Placas NVIDIA de 6 a 10 GB: na página inicial, em **Correção de crash NVIDIA**, clique em **Aplicar correção** (pede administrador).
6. Clique em **Jogar**. A primeira abertura demora bastante, porque monta o jogo e prepara as pipelines. Não feche a janela.

Sem o launcher: `bin\configure.cmd` uma vez e depois `aura.cmd`.

Encontrou um problema? Teste sem mods e sem overclock na placa, e mande a pasta `logs` inteira em [Issues](https://github.com/nogueiraaaabb/aura/issues).

---

## English

### What is in 2.0.0

| Area | What it does |
|---|---|
| Native mode | The game runs as a Windows program, built at the first start from the files of your own copy |
| F10 menu | The Aura Launcher's look, in the language chosen there |
| F9 panel | In the graph each hitch has the color of what caused it; **Last hitch** names it and says how long it took |
| Upscaler | FSR or OptiScaler on any supported card; DLSS on RTX |
| Frame generation | FSR, Intel XeSS, MVFG (2x to 6x, nothing to download) or ANR FG (2x, downloaded by the launcher); DLSS on RTX 40 and 50 |
| NVIDIA crash fix | Sets the shader heap to 1024 MiB, for 6 to 10 GB cards |

### Requirements
- NVIDIA GTX 16xx / RTX, or AMD RX 6000 or newer.
- A CPU with AVX2 and Windows 10 1909 or newer.
- RAM plus page file adding up to 32 GB or more, and about 10 GB free in the AURA folder.
- Your own copy of the game, version 1.0.2.1 (Xbox Series).

### Install
1. Download the zip for your card from [Releases](https://github.com/nogueiraaaabb/aura/releases) and extract all of it to a new folder. Do not extract over an old version.
2. Coming from another version: copy the `saves` folder, which is in `data\7952987A`, to the same place in the new folder.
3. Open **`Aura Launcher.exe`** and check **PC requirements**.
4. In **Installations**, pick your game's **`game_scarlett_master.exe`** and click **Apply settings**.
5. NVIDIA cards with 6 to 10 GB: on the home page, under **NVIDIA crash fix**, click **Apply fix** (it asks for administrator).
6. Click **Play**. The first start takes a long time, because it builds the game and prepares the pipelines. Do not close the window.

Without the launcher: `bin\configure.cmd` once, then `aura.cmd`.

Found a problem? Test without mods and without a card overclock, and send the whole `logs` folder in [Issues](https://github.com/nogueiraaaabb/aura/issues).

---

## Créditos / Credits
- **iBraga29**: Aura Launcher.
- **[Darner](https://git.gtahub.st/TrustNo1/Darner)**, por / by TrustNo1 e colaboradores / and contributors: a AURA 2.0 é um fork dele / AURA 2.0 is a fork of it.
- **Hustler**, por / by CoinTosser: a base do modo nativo do Darner / the base of Darner's native mode.
- **[larp](https://github.com/larpcity/larp)**: a base de todos / the base of them all.
- Todos os nomes e licenças / Every name and licence: [CREDITS](https://github.com/nogueiraaaabb/aura/blob/aura-2.0.0/CREDITS.md), [NOTICE](https://github.com/nogueiraaaabb/aura/blob/aura-2.0.0/NOTICE.md), [THIRD-PARTY-NOTICES](https://github.com/nogueiraaaabb/aura/blob/aura-2.0.0/THIRD-PARTY-NOTICES.md).

O AURA não tem vínculo com esses projetos nem com a editora do jogo. / AURA is not affiliated with these projects or with the game's publisher.

## Licença / License
[GPL-3.0-or-later](LICENSE)
