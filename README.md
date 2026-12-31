# Veincast

Mostra a tela do Android no computador, deixa controlar com mouse e teclado, e dá a agentes de IA um celular que eles conseguem usar. Sem instalar app no celular.

- **Reescrita do [scrcpy](https://github.com/Genymobile/scrcpy), mais rápida**: o cliente original, em C, foi reescrito em [Blood](https://github.com/anomalyco/blood). A imagem reage 13 ms antes, com metade da CPU e menos da metade da memória ([números](#mais-rápido-que-o-scrcpy)). Ainda [faltam recursos](#estado), como gravação e câmera.
- **Feito também para agentes**: `veincast agent` lê a tela como texto em menos de 0,1 s, contra 2,5 s do adb, e trabalha em uma tela virtual enquanto você usa o celular ([como usar](#para-agentes)).

O servidor, que roda no celular, é o oficial do scrcpy v5.2, sem mudanças.

## Para agentes

Com o adb puro, um agente espera 2,5 s para ler a tela, calcula coordenadas e ocupa o celular. Com o `veincast agent`, ele lê um texto curto, toca por referência e recebe a tela nova na mesma chamada:

```console
$ out/veincast agent open com.android.settings -s
background 702x1560 display=7
window com.android.settings "Config."
  text "Config."
  button "Pesquisar nas Configurações" ref=e1
  list scrollable ref=e2
    item "Conexões · Wi-Fi • Bluetooth • Gerenciador de chip" ref=e5
    …
$ out/veincast agent tap e5 -s
```

- **Não atrapalha você**: os apps abrem em uma tela virtual. Sem janela no PC, e a tela do celular fica livre. `--phone` usa a tela real.
- **Não toca no item errado**: se o que a ref indicava sumiu ou mudou, o comando falha em vez de tocar.
- **Não precisa de `sleep`**: `-s` espera a tela ficar estável, e `wait --text` espera um texto.
- **Aceita acentos**, que o `adb shell input text` não aceita bem.

Medido em 30/12/2026 em um S21+, por USB, em Configurações. São 5 medições no Veincast, na tela virtual, e 3 no adb:

| | `veincast agent` | adb puro |
|---|---|---|
| Ler a tela | 60 a 75 ms | 2,5 s (`uiautomator dump`) |
| Screenshot | 55 a 110 ms | 1,5 s (`screencap -p`) |

Uma ação com `-s` leva cerca de 1 s, porque espera a tela nova ficar estável. A primeira chamada demora mais (0,9 s na tela real), porque envia e inicia o auxiliar.

Comandos: `open`, `snapshot`, `tap`, `type`, `key`, `scroll`, `swipe`, `wait`, `screenshot`, `apps` e `close`. Veja `out/veincast agent --help`. Com vários aparelhos, use `ANDROID_SERIAL`.

Para ensinar o seu agente, dê a ele a skill [`skills/veincast-agent`](skills/veincast-agent/SKILL.md). Os detalhes estão em [Como o agente funciona](#como-o-agente-funciona).

## Mais rápido que o scrcpy

Medido em 30/12/2026, em 1080x2400, contra o scrcpy 5.2 no modo padrão (VA-API). Com o celular em economia de energia, 60 Hz, 2 rodadas por cliente e um jogo aberto no PC:

| | Veincast | scrcpy | |
|---|---|---|---|
| Da rolagem até a imagem mudar, mediana / p95 | 46,2 / 55,6 ms | 59,2 / 66,0 ms | -22% / -16% |
| Do pacote até a tela, mediana / p95 | 2,5 / 4,9 ms | 3,3 / 5,9 ms | -24% / -17% |
| Da abertura até a imagem | 861 ms | 1123 ms | -23% |

Com um vídeo repetido, sem o celular e sem o jogo:

| | Veincast | scrcpy | |
|---|---|---|---|
| CPU a 60 fps, por segundo | 28 ms | 59 ms | -53% |
| CPU parado, por segundo | 6 ms | 20 ms | -70% |
| Memória (PSS) | 70 MB | 181 MB | -61% |

O que pesa contra:

- A maior parte do ganho na reação vem do encoder do celular, que o Veincast põe em modo rápido. Em troca, a imagem em movimento fica um pouco mais grossa.
- São poucas rodadas com o celular, em um só aparelho e um só PC.
- Com o vídeo gravado, contando até a GPU terminar, a mediana empata (2,1 ms) e o scrcpy ganha no p95 (2,8 contra 3,7 ms).

As tabelas completas e os dados brutos estão em [`tools/bench/resultados`](tools/bench/resultados/2026-12-30/README.md), e o método em [`tools/bench`](tools/bench/README.md).

## Usar

```sh
blood build veincast.main --release -o out/veincast
out/veincast            # espelha o aparelho
out/veincast --help
```

O programa procura o servidor em `server/`, ao lado da pasta do binário, ou em `$VEINCAST_SERVER`.

Atalhos do scrcpy, com Alt esquerdo ou Super: `Alt+H` início, `Alt+B` voltar, `Alt+S` recentes, `Alt+V` colar, `Alt+←/→` girar a janela, `Alt+F` tela cheia, `Alt+Q` sair. Os nossos:

- `Alt+L`: trava o toque, com moldura vermelha.
- `Alt+E`: corta ou mostra as barras pretas. `--keep-bars` começa sem cortar.
- `Alt+W`: ajusta a janela à imagem, também no Hyprland.
- `pkill -USR1 -x veincast` ajusta a janela e `pkill -USR2 -x veincast` trava, para uso em uma barra.

Opções que não são óbvias:

- `--power-saving`: usa os padrões do servidor. Gasta menos bateria, com mais atraso.
- `--video-encoder=NOME` e `--video-codec-options=chave[:tipo]=valor,...`: os seus valores vencem os nossos.
- `--software-decoder`: decodifica na CPU, sem Vulkan.
- `--tcpip[=[+]IP[:PORTA]]`: conecta pela rede (Wi-Fi, Tailscale; porta 5555). Sem endereço, passa o aparelho do cabo para o Wi-Fi. `+` reconecta.
- `--keep-active`: mantém o aparelho acordado também na bateria.

## Estado

Feito no Linux e testado em um Galaxy S21+ (Android 15), por USB:

- Vídeo H.264 na GPU, com o decoder em Blood puro como reserva. Troca de tamanho e de cor.
- Clique, rolagem, teclado com acentos, atalhos, trava e giro da janela.
- Janela no Hyprland: flutua, centraliza e toma a forma do celular.
- `veincast agent`: todos os comandos. Ainda sem teste: outro aparelho, e a tela virtual com o celular bloqueado ou fora do cabo.
- Túnel por `adb reverse` e por `adb forward`, e tela virtual (`--new-display`).

Escrito, mas ainda sem teste:

- Som: o fluxo abre e toca, mas ninguém ouviu ainda.
- `--tcpip` e a troca de encoder após uma recusa: só com um adb simulado.
- Área de transferência nos dois sentidos, pinça, tela de toque e giro do aparelho.
- Tela cheia, pausa, `-S`, `-w`, `--crop` e fechar pelo botão da janela.
- GPU AMD ou Intel.

Problema aberto: em 1 de mais de 100 sessões de teste, o servidor ignorou todos os comandos. A causa é desconhecida.

Falta: gravação, câmera, gamepad, teclado e mouse UHID, soltar arquivos, H.265 e AV1, macOS e Windows.

## Como funciona

| Pasta | O que é |
|---|---|
| `app/` | O cliente: `adb` e `server` (conexão), `link` (sockets), `video`, `audio`, `input`, `keys`, `screen`, `control` (mensagens) |
| `agent/` | O auxiliar do `veincast agent` no celular; o lado do PC é `app/agent.blood` |
| `pkg/gpu/` | O decoder H.264 com Vulkan Video, por FFI |
| `pkg/sdl/` | As funções do SDL3 que usamos, por FFI, sem código C |
| `pkg/transfuse/` | O decoder H.264 do [transfuse](https://github.com/oglassdev/transfuse) (commit `c250ee5`), em Blood puro |
| `server/` | O servidor oficial, a licença do scrcpy e o auxiliar compilado |
| `tools/decode/` | Mede o decoder e grava o resultado para comparar com o FFmpeg |
| `tools/bench/` | Compara o Veincast com o scrcpy original |

Uma thread lê e decodifica o vídeo e deixa só o quadro mais novo para a principal, que cuida da janela. Som, envio e recebimento têm uma thread cada.

### Decisões

- **SDL3 e não o pacote `ui`**: aceita YUV direto, dá áudio e entrada, e é o que o scrcpy usa.
- **Som em PCM** (`audio_codec=raw`): custa 1,5 Mbit/s e dispensa o decoder de Opus, que não existe em Blood.
- **Cópia do transfuse**: ele só decodifica arquivos inteiros. O `h264/decode/live.blood` é nosso e decodifica um quadro por vez, sem atraso. Não aceita quadros B, que o servidor não pede. Tiramos os encoders, o HEVC e os testes.
- **3 linhas de macroblocos em paralelo, no máximo**: os anéis do transfuse guardam 4 linhas; com 4 threads, a imagem sai errada de vez em quando.
- **Vulkan Video e não NVDEC**: tem o mesmo atraso aqui e também existe em AMD e Intel. A imagem é desenhada onde foi decodificada, sem passar pela CPU. Se falhar, o decoder em Blood assume.
- **Encoder**: usa `OMX.Exynos.AVC.Encoder` quando o celular tem, com `operating-rate=32767` e sem quadros-chave periódicos. Se ele recusar, tenta o do aparelho e depois o padrão do servidor. O que funcionou fica em `~/.cache/veincast`, por aparelho e versão do Android. Depois de um erro no vídeo, o cliente pede uma imagem completa.
- **Limite da Samsung**: o encoder derruba o servidor se os argumentos passarem de 255 bytes. O Veincast tira primeiro as opções dele e avisa.
- **Arquivos no celular**: o servidor fica em `/data/local/tmp/veincast` e só é enviado se faltar ou mudar. A pasta é somente leitura, para a limpeza do servidor não apagar o arquivo; para apagar, use `chmod 755` antes.

### Como o agente funciona

- **Auxiliar no celular** (`agent/`, em Java): um `.jar` iniciado com `app_process`, como o servidor do scrcpy. Usa o `UiAutomation`, a mesma API do `uiautomator`, mas fica vivo entre as chamadas. Sai após 10 minutos sem uso.
- **Tela virtual**: uma só, do tamanho da tela real, criada no primeiro `open` e reaproveitada. Sem ela, os comandos falham em vez de ir para a tela real. O teclado não aparece. Se o app já estava aberto na tela real, o `open` o leva para a virtual.
- **Ver o agente trabalhar**: o snapshot mostra `display=N`; `veincast --display-id N` deve espelhar essa tela (sem teste).
- **Só um por vez**: o Android aceita um cliente do `UiAutomation`. Com o auxiliar vivo, `uiautomator dump`, Appium e semelhantes falham.
- **Acessibilidade**: com o auxiliar vivo, os apps podem ver a acessibilidade como ligada. Alguns apps de banco podem reclamar.
- **Acesso**: o auxiliar só atende o usuário do adb. Os outros apps do celular são recusados.
- **Refs**: as listas reaproveitam as linhas, então um ref confere o texto antes do toque e falha se ele mudou. Se só os números mudaram e o lugar é o mesmo (um relógio), vale.
- **Conexão**: o CLI fala direto com o servidor do adb (porta 5037), sem iniciar processos nem abrir portas.

O `.jar` pronto fica em `server/`. Para compilar após mudar `agent/`, com um JDK e o Android SDK: `mise x java@temurin-25 -- agent/build.sh`.

### Detalhes do desempenho

Da captura até o PC são 9,3 ms, contra 18,1 ms com o encoder padrão. Em movimento, a imagem fica um pouco mais grossa (QP 22 contra 19); `-b 12M` deve compensar.

O resto do atraso é do celular. Com 120 Hz a estimativa é cortar mais 15 a 18 ms, sem medição ainda: a economia de energia prende a tela em 60 Hz.

O decoder em Blood e o da GPU dão resultado idêntico ao do FFmpeg, bit a bit. Muitas telas virtuais em sequência travam a interface do celular (aconteceu com 20 em um minuto): nos testes, use poucas e com pausa.

```sh
ffmpeg -i video.mp4 -c:v libx264 -bf 0 -x264-params aud=1 a.h264
blood build decode.main --release -o out/decode && out/decode a.h264 a.yuv
```

## Protocolo

- Documentação: [`doc/develop.md`](https://github.com/Genymobile/scrcpy/blob/master/doc/develop.md) do scrcpy.
- O protocolo é interno e muda entre versões. O servidor recusa um cliente de versão diferente, então a versão do servidor fica fixa aqui. A mais nova em 30/12/2026 é a v5.2, mas o texto da documentação descreve a 4.0: confira no código da versão escolhida.
- Até três sockets, abertos nesta ordem: vídeo, áudio e controle.

## Licença

O código do Veincast é [0BSD](LICENSE): use, mude, venda e distribua como quiser, sem precisar dar crédito.

O que veio de terceiros mantém a licença original, com os créditos em [`NOTICE`](NOTICE):

- **scrcpy**: Apache-2.0, em `server/LICENSE`. Vale para o servidor e para o que o cliente deriva dele. O Veincast é um port não oficial.
- **transfuse**: MIT, em `pkg/transfuse/LICENSE`.

## Ambiente

- Blood 0.0.28, conforme definido em `workspace.blood`.
- O programa procura o `adb` em `~/Android/Sdk/platform-tools`. Para indicar outro caminho, use `$ADB`.
- SDL3 do sistema. O Blood avisa que o Clang 23.1.5 tem um erro de vetorização em `-O2`; a comparação com o FFmpeg não mostrou problema.
- Referências: `blood guide` e `blood guide std`.
