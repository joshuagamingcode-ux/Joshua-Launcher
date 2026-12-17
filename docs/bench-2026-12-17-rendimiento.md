# Rendimiento en ciudad, 2026-12-17 (RX 9060 XT 16 GB)

Medición de la fase de rendimiento de **Joshua Launcher 1.3.0** sobre la base de la 1.2.1 + fidelidad (commit
`9f48702`). Equipo: AMD Radeon RX 9060 XT 16 GB (RDNA 4), driver 32.0.32029.2010, 12 procesadores lógicos,
32 GB de RAM, salida 2560×1440 sin bordes.

Ajustes de la prueba (los mismos en todas las ejecuciones): FSR 4.1.2 Calidad mejorada (render 1872×1056),
XeFG 2x, límite de 60 fps (30 fps reales con VSync), VSync activado, movimiento/tráfico al 75 %, desenfoque de
fondo, viñeta, bordes oscuros y bruma de calor activados.

## Método

- **Banco guiado (`LARP_BENCH`):** `wait_world` (espera al jugador en el mundo), `env` (12:00, despejado),
  `teleport` a la calle (`x=-812.09, y=-1013.94, z=6.08`), 10 s de espera y 25 s de medida con
  `BENCH_SPOT_START` / `BENCH_SPOT_END` (fotogramas presentes / tiempo). Al final `exit` guarda la caché de
  pipelines. La variante `street_turn` añade un giro de cámara con el stick derecho (`rx=1.0`, 1,6 s) antes de
  medir para provocar ventanas limitadas por GPU.
- **FPS:** líneas de `joshua_gpu::host` (cada 5 s: fps, ms/fotograma, espera de GPU, dibujos/fotograma y uso de
  la tarjeta) y media de 25 s de `BENCH_SPOT_END`. Las comparaciones de fps se hicieron **sin** `LARP_CARD_TIMES`.
- **Desglose de GPU:** `LARP_CARD_TIMES=1` (marcas de tiempo entre programas; la mediana de las ventanas de
  5 s de la medida). Las marcas añaden algo de coste, por eso las cifras absolutas están ligeramente infladas;
  antes y después se midieron igual.
- **Antes:** conjunto `shader-replace` de la 1.2.1 (base `replace-amd` de VIctory Bogdy 2.4.0).
  **Después (1.3.0):** ese mismo conjunto más 22 reemplazos del conjunto `replace` de VIctory Bogdy 2.4.0
  (18 directos y los 4 de vértice de iluminación por mosaicos adaptados) y el port estructurado de
  `191ecaed66eea3b1` con `[WaveSize(32)]` añadido.

## Resultados (conjunto final de la 1.3.0)

### 1. Calle, vista de la partida guardada (~6.900–7.360 dibujos/fotograma)

| Métrica | Antes | Después | Cambio |
|---|---|---|---|
| Trabajo de la cola gráfica (mediana, `LARP_CARD_TIMES`) | 27,91 ms | 25,90 ms | **−2,01 ms (−7,2 %)** |
| `BENCH_SPOT_END` (25 s, con marcas) | 750/25 s = 30,00 fps | 750/25 s = 30,00 fps | tope de 30 fps |
| Uso de GPU con el tope (ventanas de 5 s) | 93–97 % | 88–92 % | ~−5 puntos |

Tiempo por fotograma (ms, mediana de 7 ventanas de 5 s con `LARP_CARD_TIMES`):

| Programa (hash) | Antes | Después |
|---|---|---|
| `CS_ShadowRenderTiledCascades` (`191ecaed66eea3b1`, compute) | 1,973 | **0,281** |
| Sondas GI en pantalla (`2dc364df5d3278b8`, compute) | 0,625 | **0,482** |
| GI temporal (`34fb51b8a0312e82`, compute) | 0,370 | **0,283** |
| `PS_DeferredTextured` (`43e24028d4a1faef`, con malla `b7a81f5b96f4ca93`) | 0,322 | ≤ 0,28 |
| Sondas SSS (`940c2635dc1312f4`, compute) | 0,249 | < 0,28 |
| Máscaras de material (`f0c91b4d2578f5bf`, compute) | 0,232 | < 0,28 |
| Pase FSR (FSR 4.1.2) | 1,254 | 1,263 |
| Iluminación por mosaicos (vértice `25ebc92075b62822` + píxel `60aa3af524b8e3d4`) | 0,742 | **0,581** |

Los huecos entre listas de la cola gráfica (`between lists`) pasan de 5,4 a 7,4 ms en la ejecución con marcas:
son tiempo en que la GPU ya ha terminado y espera al tope de fotogramas, no coste de GPU.

### 2. Vista girada con el stick derecho (ventanas limitadas por GPU, ~6.600–7.350 dibujos)

| Métrica | Antes | Después |
|---|---|---|
| Media de 25 s (`BENCH_SPOT_END`) | 742/25 s = **29,68 fps** | 750/25 s = **30,00 fps** |
| Ventanas de 5 s durante la medida | 30,0 · 29,4 · 28,7 · 30,1 · 30,0 · 29,8 fps | 30,0 en todas |
| Uso de GPU | 94–100 % | 85–95 % |

### 3. FSR 4.1.2 frente a FSR 3.1

| Pase | FSR 4.1.2 | FSR 3.1.6 |
|---|---|---|
| `layer: FSR upscaling` (ms/fotograma) | 1,21–1,27 | 0,78–0,81 |
| Trabajo total de la cola gráfica (mediana) | 25,90 ms (conjunto final) | ~25,3 ms (con el conjunto candidato de 22 reemplazos) |

FSR 3.1 dedica menos tiempo a su pase, pero el uso total de GPU en esta tarjeta quedó parecido; FSR 4.1.2
sigue siendo el predeterminado por su nitidez.

## Notas de estabilidad

- **`191ecaed66eea3b1`** del conjunto `replace` (port estructurado, sin `[WaveSize]`) **colgó la GPU** al entrar
  al mundo en la RX 9060 XT (`0x887A0006`, pérdida de dispositivo reproducible en 3 de 3 ejecuciones). Añadir
  `[WaveSize(32)]` antes de `[numthreads(256, 1, 1)]` lo corrige; la variante ancha (`heap-2097152`) se compiló
  con el mismo atributo.
- **Los 4 reemplazos de vértice de iluminación por mosaicos** (`25ebc92075b62822`, `1d7b30217b395cd8`,
  `23f70fe3863757dc`, `72c739b61097456d`) usan `tiled_light_rect.hlsli`. El original supone que el host expande
  cada rectángulo de 3 vértices a 6 (`vid / 6`); esta capa completa los rectángulos con una etapa de geometría
  (`rect_list_gs`) a partir de los 3 vértices de la VS, así que se adaptó el índice a `vid / 3` (el resto del
  cálculo de la tesela es igual). Con el original la iluminación por mosaicos se rompía y la mitad inferior de
  la pantalla mostraba una imagen de reflejo sobresaturada; con la versión adaptada la imagen es correcta
  (verificado con capturas en dos ejecuciones del ejecutable desplegado: 109 reemplazos usables, 0 rechazados).
- `0aa7934094794dbf` conserva la versión anterior (no se sustituyó por la del conjunto `replace`).
- Reemplazos nuevos de la 1.3.0: `0908c3a85098c08c`, `1d7b30217b395cd8`, `23f70fe3863757dc`, `25ebc92075b62822`,
  `2d0cace65bc05bb2`, `2dc364df5d3278b8`, `34fb51b8a0312e82`, `43e24028d4a1faef`, `43fc2af1f70920f1`,
  `456f02b52910aabc`, `5bd95fdec765c0d6`, `64ea0f3428db6a24`, `6539386abadf88c7`, `6697dff15287e544`,
  `72c739b61097456d`, `940c2635dc1312f4`, `a25ed0e3d4d521ba`, `b1317a69b11072be`, `e732a8b4bea4c0dd`,
  `eae3498e6553afa8`, `f0c91b4d2578f5bf`, `f841ad74ec6e7367` (más `b1317a69b11072be` en `heap-2097152`).
  El conjunto no cambia el traductor de shaders, así que la caché existente se reutiliza (**PARTIAL**).
