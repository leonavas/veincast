# Veincast contra scrcpy 5.2, 30/12/2026

PC com RTX 4070 Laptop (driver 620.85), Linux 7.3 e SDL 3.4. Celular Galaxy S21+ (Exynos 2100, Android 15) por USB 2.0, em economia de energia, tela em 60 Hz. Vídeo H.264 em 1080x2400, 8 Mbit/s, sem som. Tempos em ms: mediana / p95 / p99 de todas as amostras juntas.

O scrcpy está no modo que ele escolhe sozinho aqui, com decodificação na GPU (VA-API). O modo por software está nos arquivos.

## Resultado final

Com o celular, versão com GPU e encoder rápido (`final-celular.json`):

| | Veincast | scrcpy |
|---|---|---|
| Da rolagem até a imagem mudar | **46,2 / 55,6 / 58,6** | 59,2 / 66,0 / 69,7 |
| Parte do celular e do cabo | **43,4 / 49,7 / 55,7** | 55,3 / 61,6 / 61,9 |
| Do pacote até a tela | **2,5 / 4,9 / 7,2** | 3,3 / 5,9 / 7,6 |
| Da abertura até a imagem, nas 2 rodadas | **859 e 863** | 1009 e 1238 |

São só 2 rodadas por cliente, com um jogo aberto no PC (GPU em 44 a 79%). O scrcpy perdeu 4 das 30 amostras de rolagem, sem causa conhecida.

Com um vídeo gravado, sem celular e sem jogo, 7 rodadas (`final-gravado.json`):

| | Veincast | scrcpy |
|---|---|---|
| Do pacote até a GPU terminar | 2,1 / 3,7 / 6,0 | 2,1 / **2,8 / 3,8** |
| CPU a 60 fps, por segundo | **28** | 59 |
| CPU com a tela parada, por segundo | **6** | 20 |
| Memória (PSS) | **70 MB** | 181 MB |
| Máximo de fps, decodificados / mostrados | 626 / **625** | **756** / 554 |

## Evolução

Da rolagem até a imagem mudar, com o celular. Cada linha é uma sessão diferente, então compare os dois clientes dentro da linha:

| Versão | Veincast | scrcpy | Arquivo |
|---|---|---|---|
| Primeira, decoder na CPU | 65,8 | **58,4** | `inicial.json` |
| Decoder na GPU | 56,9 | **54,1** | `gpu-sem-encoder.json` |
| GPU e encoder rápido | **46,2** | 59,2 | `final-celular.json` |

## Encoder do celular

Da captura até a chegada no PC, 2 sessões de 17 s cada, mediana de cada sessão:

| | Encoder rápido | Padrão do scrcpy |
|---|---|---|
| Sessões | **9,31 e 9,33** | 18,08 e 18,06 |
| p95 | **10,9 e 10,8** | 22,0 e 22,0 |
| QP em movimento, p50 / p95 (menor é melhor) | 22 / 28 | **19 / 27** |

## Limites

- Sem medição em 120 Hz nem com a economia de energia desligada.
- O último ajuste de sincronização com a GPU entrou depois das medições acima. Com o vídeo gravado, ele deu cerca de 0,1 ms.
- O tempo do monitor não entra na conta.

## Arquivos

Saída do `bench.py --json`: `replay` é o vídeo gravado, `finish` espera a GPU, `load` é CPU e memória, `phone` é o celular. `latency` é do pacote ao present, `input` é da rolagem à imagem, `device` é a parte do celular e do cabo.
