# Veincast

Port do [scrcpy](https://github.com/Genymobile/scrcpy) em [Blood](https://github.com/anomalyco/blood): mostra a tela do Android no computador e deixa controlar com mouse e teclado, sem instalar app no celular.

O Veincast porta o **cliente** (em C no original) e usa o **servidor oficial** v5.2 sem mudanças.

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
| `pkg/gpu/` | O decoder H.264 com Vulkan Video, por FFI |
| `pkg/sdl/` | As funções do SDL3 que usamos, por FFI, sem código C |
| `pkg/transfuse/` | O decoder H.264 do [transfuse](https://github.com/oglassdev/transfuse) (commit `c250ee5`), em Blood puro |
| `server/` | O servidor oficial e a licença do scrcpy |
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

### Números

Medidos em 30/12/2026, em 1080x2400, contra o scrcpy 5.2 no modo padrão (VA-API). Tabelas completas e dados brutos em [`tools/bench/resultados`](tools/bench/resultados/2026-12-30/README.md). Com o celular em economia de energia, 60 Hz, 2 rodadas por cliente e um jogo aberto no PC:

| | Veincast | scrcpy |
|---|---|---|
| Da rolagem até a imagem mudar, mediana / p95 | 46,2 / 55,6 ms | 59,2 / 66,0 ms |
| Do pacote até a tela, mediana / p95 | 2,5 / 4,9 ms | 3,3 / 5,9 ms |
| Da abertura até a imagem | 861 ms | 1123 ms |

Com um vídeo repetido, sem o celular e sem o jogo:

| | Veincast | scrcpy |
|---|---|---|
| CPU a 60 fps / parado, por segundo | 28 / 6 ms | 59 / 20 ms |
| Memória (PSS) | 70 MB | 181 MB |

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
