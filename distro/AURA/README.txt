(EXPERIMENTAL) AURA PARA AMD v1.0.3
===================================

ISTO E APENAS UM EXPERIMENTO para tentar rodar o AURA em placas AMD.
Testado por jogadores so numa RX 7600. Pode nao abrir, travar ou ter
problemas graficos. Se der problema, mande o arquivo logs\play.log.

(LEMBRANDO QUE ESTA BUILD FOI TESTADA E FEITA DIRETAMENTE PARA MEU PC "GTX1660 6GB, 16RAM, WIN10, DRIVER 621.57 E XEON E5 2640 V3)
(E CASO TENHA CONFIGURACOES PRONTA NO SETTINGS.INI FORAM FEITAS TOTALMENTE PARA MINHA CONFIGURACAO)

PLACAS: AMD Radeon RX 6000 ou mais nova (RX 6600, 6700, 7000, 9000...).
NAO FUNCIONA: RX 580, RX 570, RX 5000, Vega (o driver delas nao tem o
recurso do DirectX 12 que o jogo exige; o jogo fecha em segundos).

PT-BR
ATUALIZAR DA v1.0.0, v1.0.1 OU v1.0.2 PARA A v1.0.3 (sem baixar tudo de novo)
1. Feche o jogo.
2. Baixe o zip UPDATE da release e extraia por cima da sua pasta AURA (substituir tudo).
   Troca o aura.exe, o launcher, options.ini, README e o settings.ini (F10).
   Seus saves (data\7952987A\saves) e o cache nao sao tocados.
3. Abra o aura.cmd normalmente.

INSTALAR DO ZERO
1. Extraia o zip inteiro (nao abra os arquivos de dentro do WinRAR).
2. configure.cmd: digite o caminho da pasta onde esta o game_scarlett_master.exe.
3. aura.cmd abre o jogo. A primeira abertura compila as pipelines e os
   shaders para a sua placa (demora, uma vez). Nao feche antes de 100%.
4. OPCIONAL: save pronto na pasta save-pronto. Copie save-pronto\0009000000000001
   para AURA\data\7952987A\saves (feche o jogo antes; faca backup do seu save).
A geracao de frames vem desligada: ligue no F10 ("Geracao de quadros" 2x);
desligar no F10 desliga na hora.
v1.0.3: a compilacao das pipelines na primeira abertura usa mais nucleos
(ate 16 em PCs de 32 GB de RAM) e nao repete shaders.
RAM + arquivo de paginacao precisam somar 32 GB ou mais (o aura.cmd avisa).
Logs: logs\play.log.

EN
UPDATE FROM v1.0.0, v1.0.1 OR v1.0.2 TO v1.0.3 (no full download)
1. Close the game.
2. Download the UPDATE zip from the release and extract it over your AURA folder (replace all).
   It replaces aura.exe, the launcher, options.ini, README and settings.ini (F10).
   Your saves (data\7952987A\saves) and the cache are not touched.
3. Open aura.cmd as usual.

(EXPERIMENTAL) AURA FOR AMD - only an experiment to try running AURA on
AMD cards. Player-tested on an RX 7600 only. Radeon RX 6000 or newer only; RX 580,
RX 5000 and Vega do not work. Extract the whole zip, run configure.cmd
(path to game_scarlett_master.exe), then aura.cmd. Send logs\play.log
if it fails. v1.0.3: the first start compiles pipelines on more cores
(up to 16 on 32 GB PCs) without compiling a shader twice; frame generation is
off, turn it on and off in F10. RAM + page file must add up to 32 GB+.

bin\xess: frame generation files, see bin\xess\LICENSE.txt.
GPL-3.0-or-later. No game files are included.
