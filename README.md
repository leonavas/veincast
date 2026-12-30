# Veincast

Port do [scrcpy](https://github.com/Genymobile/scrcpy) em [Blood](https://github.com/anomalyco/blood): mostra a tela do Android no computador e deixa controlar com mouse e teclado, sem instalar app no celular.

O Veincast porta o **cliente** (em C no original) e usa o **servidor oficial** v5.2 sem mudanças.

## Usar

```sh
blood build veincast.main --release -o out/veincast
out/veincast            # espelha o aparelho
out/veincast --help
```

O programa procura o servidor em `server/`, ao lado da pasta do binário, ou em `$VEINCAST_SERVER`. Os atalhos são os do scrcpy, com Alt esquerdo ou Super: `Alt+H` início, `Alt+B` voltar, `Alt+S` recentes, `Alt+V` colar, `Alt+←/→` girar a janela, `Alt+F` tela cheia, `Alt+Q` sair.

## Estado

Feito no Linux e testado em um Galaxy S21+ (Android 15), por USB:

- Vídeo H.264, com troca de tamanho e de cor.
- Clique, rolagem, teclado com acentos, atalhos e giro da janela.
- Túnel por `adb reverse` e por `adb forward`, e tela virtual (`--new-display`).

Escrito, mas ainda sem teste:

- Som: o fluxo abre e toca, mas ninguém ouviu ainda.
- Área de transferência nos dois sentidos, pinça, tela de toque e giro do aparelho.
- Tela cheia, pausa, `-S`, `-w`, `--crop` e fechar pelo botão da janela.
- Uso no Hyprland: a janela só rodou em um sway sem monitor.

Falta: gravação, câmera, gamepad, teclado e mouse UHID, `--tcpip`, soltar arquivos, H.265 e AV1, macOS e Windows.

## Como funciona

| Pasta | O que é |
|---|---|
| `app/` | O cliente: `adb` e `server` (conexão), `link` (sockets), `video`, `audio`, `input`, `keys`, `screen`, `control` (mensagens) |
| `pkg/sdl/` | As funções do SDL3 que usamos, por FFI, sem código C |
| `pkg/transfuse/` | O decoder H.264 do [transfuse](https://github.com/oglassdev/transfuse) (commit `c250ee5`), em Blood puro |
| `server/` | O servidor oficial e a licença do scrcpy |
| `tools/decode/` | Mede o decoder e grava o resultado para comparar com o FFmpeg |

Uma thread lê e decodifica o vídeo e deixa só o quadro mais novo para a principal, que cuida da janela. Som, envio e recebimento têm uma thread cada.

### Decisões

- **SDL3 e não o pacote `ui`**: aceita YUV direto, dá áudio e entrada, e é o que o scrcpy usa.
- **Som em PCM** (`audio_codec=raw`): custa 1,5 Mbit/s e dispensa o decoder de Opus, que não existe em Blood.
- **Cópia do transfuse**: ele só decodifica arquivos inteiros. O `h264/decode/live.blood` é nosso e decodifica um quadro por vez, sem atraso. Não aceita quadros B, que o servidor não pede. Tiramos os encoders, o HEVC e os testes.
- **3 linhas de macroblocos em paralelo, no máximo**: os anéis do transfuse guardam 4 linhas; com 4 threads, a imagem sai errada de vez em quando.

### Números

Medidos em 30/12/2026, em 1080x2400:

- Do último byte do pacote até entregar o quadro ao compositor: 4 a 8 ms em média, até 60 fps sem perder quadros. O primeiro quadro demora mais, porque abre a janela. O tempo no celular e no cabo não entra na conta.
- Decoder: cerca de 3 ms por quadro, e idêntico ao FFmpeg bit a bit em dois vídeos gerados.

```sh
ffmpeg -i video.mp4 -c:v libx264 -bf 0 -x264-params aud=1 a.h264
blood build decode.main --release -o out/decode && out/decode a.h264 a.yuv
```

## Protocolo

- Documentação: [`doc/develop.md`](https://github.com/Genymobile/scrcpy/blob/master/doc/develop.md) do scrcpy.
- O protocolo é interno e muda entre versões. O servidor recusa um cliente de versão diferente, então a versão do servidor fica fixa aqui. A mais nova em 30/12/2026 é a v5.2, mas o texto da documentação descreve a 4.0: confira no código da versão escolhida.
- Até três sockets, abertos nesta ordem: vídeo, áudio e controle.

## Licença

O scrcpy é Apache-2.0. Como isto é um port, o texto da licença e os avisos de copyright dele acompanham o projeto, inclusive na distribuição do servidor. O projeto se apresenta como port não oficial. O transfuse é MIT, com a licença em `pkg/transfuse/LICENSE`. A licença do Veincast ainda não foi escolhida.

## Ambiente

- Blood 0.0.28, conforme definido em `workspace.blood`.
- O programa procura o `adb` em `~/Android/Sdk/platform-tools`. Para indicar outro caminho, use `$ADB`.
- SDL3 do sistema. O Blood avisa que o Clang 23.1.5 tem um erro de vetorização em `-O2`; a comparação com o FFmpeg não mostrou problema.
- Referências: `blood guide` e `blood guide std`.
