# Comparar com o scrcpy

Mede o Veincast e o cliente original do scrcpy 5.2 no mesmo PC, com as mesmas opções: 8 Mbit/s, H.264, sem som.

```sh
tools/bench/bench.py                # tudo: cerca de 4 min, com o celular no USB
tools/bench/bench.py --no-phone     # só o vídeo gravado, cerca de 2 min
tools/bench/bench.py --runs 10 --json /tmp/r.json
```

Precisa de `sway`, `ffmpeg`, `ninja`, `git`, `uv` (ou `meson`), `adb`, Blood e os cabeçalhos do SDL3 e do FFmpeg. O clone do scrcpy fica em `/work/veincast-ref/scrcpy`; use `--scrcpy` para outro caminho ou uma URL. O primeiro uso compila o scrcpy em `/tmp/veincast-bench`. O Veincast é compilado de novo a cada vez, em uma cópia.

## O que é medido

- **Três clientes:** `veincast`, `scrcpy-sw` (`--hwdec=disabled`) e `scrcpy-hw` (`--hwdec=vaapi`, que é o que o scrcpy escolhe sozinho aqui).
- **Com o celular:** a lista de Configurações em uma tela virtual. A roda do mouse vem de um mouse virtual, e o tempo vai até a primeira imagem que mudou. Só conta a rolagem para baixo, porque a primeira imagem dela passa de 60 kB e não se confunde com a animação anterior.
- **Sem o celular:** o script faz o papel do `adb` e do servidor e manda sempre o mesmo vídeo a 60 fps, depois o mais rápido que o cliente aceita. É o número mais estável para comparar otimizações.
- **CPU e memória:** nos binários sem alteração. "Still screen" são 10 imagens por segundo, porque o celular repete a última imagem nesse ritmo quando nada muda.

Cada célula traz o valor de todas as amostras e, entre parênteses, a menor e a maior execução. Diferença menor que essa faixa é ruído. A ordem dos clientes gira a cada rodada, e cada execução espera a máquina acalmar; se outros programas usarem mais de 5 núcleos, ela é repetida.

O fim da conta é o retorno do `SDL_RenderPresent`, nos dois clientes. Quem decodifica na GPU pode deixar trabalho para depois desse retorno, por isso as linhas "packet to card done" repetem o vídeo gravado com `finish.c` carregado por `LD_PRELOAD`: ele espera a GPU terminar de desenhar cada imagem (`vkQueueWaitIdle` ou `glFinish`). O que o monitor faz depois não aparece.

"start to picture, less the phone" desconta os 0,7 s que o celular de mentira demora para responder; um de verdade demora mais.

**Cuidado com o celular:** cada execução cria uma tela virtual. Com uma a cada 5 segundos, a interface do celular travou e o Android a reiniciou. Por isso são só 2 execuções longas por cliente (`--phone-runs`), com 5 s de descanso.

## Pontos de medição

`scrcpy.patch` (no scrcpy) e a lista `POINTS` do script (no Veincast) acrescentam aos dois clientes as mesmas linhas no stderr, `T <ponto> <agora> <chegada do pacote> <valor>`, em microssegundos (`CLOCK_MONOTONIC`):

| Ponto | Quando |
|---|---|
| `R` | o pacote chegou inteiro (valor: tamanho) |
| `D` | a imagem saiu do decoder; com decodificação na GPU, pode ser só a entrega do trabalho a ela, e aí vale o "packet to card done" |
| `U` | a textura foi atualizada |
| `P` | o present retornou |
| `E` | o cliente recebeu o clique ou a roda |
| `S` | a mensagem foi escrita no socket |

A lista procura linhas em `app/`, e não um trecho exato, para sobreviver a outras mudanças. Se uma linha sumir, o script diz qual ponto ficou sem lugar: ajuste a lista.

## O que ele muda

Nada fica alterado. A janela abre em um `sway` sem monitor, e os clientes e o `sway` são encerrados no fim, também com Ctrl+C. No celular, só existem a tela virtual e o servidor, que somem com o cliente. O celular é usado sob a trava `/tmp/vc/phone.lock` (`--lock`), se a pasta existir.
