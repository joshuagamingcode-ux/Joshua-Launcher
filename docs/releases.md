# Versiones y notas de publicación

**Joshua Launcher** publica sus versiones en la página de *Releases* de GitHub del proyecto. Todas las notas de versión y este documento se escriben en español.

## Numeración y estado

Las versiones siguen `MAJOR.MINOR.PATCH`:

- **PATCH:** correcciones y ajustes pequeños sin cambios de formato ni de caché.
- **MINOR:** funciones nuevas compatibles, como ajustes gráficos, Joshua Menu o perfiles de escalado.
- **MAJOR:** cambios que rompen la compatibilidad con ajustes, perfiles o caché anteriores.

La versión actual es **1.3.1**, publicada el 18 de diciembre de 2026. Añade Frame Warp experimental con integración en XeFG 2x sobre todo lo de la **1.3.0** (fidelidad, bloque de rendimiento en ciudad y shaders de reemplazo optimizados), que a su vez incluía lo de la **1.2.1** y la **1.2.0**. La versión anterior era la 1.3.0.

## Qué incluye cada versión

Cada versión se distribuye como un único **`JoshuaLauncher.exe`** que contiene el lanzador, el motor, el runtime D3D12 Agility SDK, FidelityFX, DLSS, los shaders de reemplazo y Joshua Menu. En el primer inicio, el ejecutable extrae estas carpetas junto a sí mismo:

- `D3D12\`
- `fsr\`
- `dlss\`
- `shader-replace\`
- `mods\` (incluye `JoshuaMenu.asi`, `ViceHook.dll`, los datos y traducciones de `JoshuaMenu\` y sus licencias en `JoshuaMenu\licenses\`)

**No se incluyen archivos, código ni recursos del juego.** Necesitas tu propia copia de la versión Xbox Series (compilación 1.0.2.1).

Los ajustes, perfiles y partidas guardadas se conservan en `%LOCALAPPDATA%\JoshuaLauncher`, separados de otros forks de larp. La caché de shaders, pipelines y DirectStorage se guarda por defecto en `%LOCALAPPDATA%\JoshuaLauncher\cache`.

## Actualizar

1. Cierra el juego y Joshua Launcher.
2. Sustituye `JoshuaLauncher.exe` por la nueva versión.
3. Inicia el juego desde el lanzador. Al arrancar se refrescan automáticamente `D3D12\`, `fsr\`, `dlss\`, `shader-replace\` y `mods\` si cambiaron.

Los ajustes de `%LOCALAPPDATA%\JoshuaLauncher` no se tocan al actualizar. La caché de shaders y pipelines se conserva mientras la clave de caché siga siendo válida; si cambia el traductor de shaders o una clave global de pipelines, se reconstruye sola en el siguiente inicio.

## Etiqueta de caché en las notas

Cada nota de versión indica, justo debajo del título, qué ocurre con la caché al actualizar desde la versión anterior:

| Etiqueta | Significado |
|---|---|
| **NONE** | No se recompilan shaders ni pipelines. Basta con sustituir el ejecutable; la caché de `%LOCALAPPDATA%\JoshuaLauncher\cache` sigue siendo válida. |
| **PARTIAL** | Solo se invalidan y reconstruyen los shaders, pipelines o variantes afectadas por el cambio (por ejemplo, una variante nueva del pase final o un ajuste localizado). El resto de la caché se reutiliza. |
| **FULL** | Cambia el traductor de shaders, la clave global de la caché o el estado global de pipelines, por lo que se reconstruye la traducción de shaders y/o los blobs de pipelines. Conserva la caché: se invalida sola. |

Los cambios que solo afectan al lanzador, a Joshua Menu, a la interfaz o a la documentación suelen ser **NONE**. Las variantes nuevas de shaders de reemplazo suelen ser **PARTIAL**. Los cambios en el traductor de shaders o en las claves globales de caché son **FULL**.

## Verificar una descarga

Cada nota de versión incluye el tamaño y el SHA-256 de `JoshuaLauncher.exe`. En PowerShell:

```powershell
Get-FileHash .\JoshuaLauncher.exe -Algorithm SHA256
```

Compara el valor obtenido con el publicado en la nota de la versión.

## Notas de la versión 1.3.1

**Caché: NONE.** No cambia el traductor de shaders ni las claves de caché; la caché existente se reutiliza. Frame Warp compila sus propios pases una vez al usarlo.

- **Frame Warp (experimental):** reproyección tardía propia para la latencia de giro de cámara (stick derecho o ratón), sin código ni runtime de NVIDIA. Predice la cámara del siguiente fotograma a partir del giro de los dos últimos (amortiguado y limitado a ~2,2°) y tuerce la escena justo antes de mostrarla; la interfaz se dibuja encima sin moverse.
- **Integración con XeFG 2x:** el fotograma real se deforma antes de entregarlo a XeFG y se transforman también su cámara, profundidad y vectores de movimiento, para que los fotogramas interpolados salgan del fotograma ya adelantado. Con Frame Warp apagado, XeFG recibe exactamente las mismas entradas que antes.
- **Ajuste:** F10 → Fotogramas → Latencia → **Frame Warp (experimental)**, o `LARP_FRAME_WARP=1`; desactivado por defecto. Se apaga con generadores distintos de XeFG (DLSS-G, FSR FG, MVFG) y necesita la interfaz en planos propios. Anti-Lag 2 sigue siendo el único pacer.
- **Alcance:** oculta parte de la latencia de giro de cámara, no la de clic, botones o acciones. Los tirones pequeños al entrar en una zona nueva parecen carga de pipelines/streaming; el frame pacing queda para una próxima iteración.
- **Verificación:** pruebas con XeFG 2x activo (30 reales/60 mostrados estables, sin avisos de XeFG y salida limpia), capturas con HUD fijo y pruebas unitarias de predicción, rotación, compilación de shaders y ajustes.

Archivo: `JoshuaLauncher.exe` - 157 651 968 bytes - SHA-256: `8FDEA4575765E4CC40D50584A648E40ED8811DE60B997FA510EC62A6EC94A5AB`.

## Notas de la versión 1.3.0

**Caché: PARTIAL.** Se añaden reemplazos de shaders nuevos y se sustituye `CS_ShadowRenderTiledCascades` por su port estructurado; no cambia el traductor de shaders. La caché de traducción existente se reutiliza y solo se recompilan los pipelines afectados. Conserva `%LOCALAPPDATA%\JoshuaLauncher\cache`.

- **Rendimiento en ciudad (shaders de reemplazo optimizados):** se incorporan 22 reemplazos optimizados del conjunto `replace` de VIctory Bogdy 2.4.0 (sondas GI en pantalla y SSS, GI temporal, máscaras de material, PBR diferido de edificios y props, terreno, follaje, pelo, composición del desenfoque de fondo, iluminación por mosaicos con los 4 shaders de vértice adaptados a la etapa de rectángulos de esta capa, nubes, niebla volumétrica, clasificación de rasterizado, iteración de proyección, mallas de peatones y operación de fórmula) y el port estructurado de `CS_ShadowRenderTiledCascades` (`191ecaed66eea3b1`) con `[WaveSize(32)]` añadido para Radeon (sin ese atributo el controlador perdía el dispositivo al entrar al mundo en la RX 9060 XT).
- **Medición (RX 9060 XT 16 GB, 1440p, FSR 4.1.2 Calidad mejorada 0.73, XeFG 2x, límite de 60 fps → 30 reales):** en una calle con ~7.000 dibujos por fotograma, el trabajo de la cola gráfica baja de **27,9 a 25,9 ms por fotograma** (−2,0 ms, −7 %); `CS_ShadowRenderTiledCascades` pasa de 1,97 a 0,28 ms y la GPU con el límite baja de 93–97 % a 88–92 %. En una vista limitada por GPU, la media de 25 s pasa de **29,68 a 30,00 fps** (ventanas de 5 s de 28,7–30,1 fps a 30,0 estables). Detalle y método en [bench-2026-12-17-rendimiento.md](bench-2026-12-17-rendimiento.md).
- **Fidelidad (cambios ya presentes desde la 1.2.1, no publicados hasta ahora):** promoción de samplers trilineales simples a anisotrópico 16x y `LARP_MIP_BIAS` para una imagen más nítida; `LARP_SHADOW_TILE_MERGE` queda como opción experimental desactivada por defecto tras el artefacto visual con sol entre árboles; corregidos los perfiles de escalado del lanzador (etiquetas, tamaños de render y perfiles seleccionados coinciden; **Calidad mejorada 0.73** incluida).
- **Guía y documentación:** el coste medido de FSR 4.1.2 (~1,2 ms por fotograma real) y FSR 3.1 (~0,8 ms) sustituye a la afirmación de que FSR 4 era casi gratis; FSR 4 sigue siendo el predeterminado por su nitidez. Se recuerda que la memoria virtual de Windows debe ser de 32 GB o más (el lanzador la comprueba); con menos, el juego puede ralentizarse o cerrarse y deja de conservar pipelines en caché entre inicios.

Archivo: `JoshuaLauncher.exe` - 157 641 728 bytes - SHA-256: `43D6105838B7B4208C49D8E490C8631BAF568EE3ACBB1E2D435011F8A820B7F5`.

## Notas de la versión 1.2.1

**Caché: NONE.** Versión de mantenimiento: no cambia shaders, pipelines ni el formato de la caché. Conserva `%LOCALAPPDATA%\JoshuaLauncher\cache`.

- **Renombrado interno de crates:** `larp-core`, `larp-pe`, `larp-loader`, `larp-hle`, `larp-gpu`, `larp-shader`, `larp-formats`, `larp-pipeline`, `larp-game` y `larp-tracy` pasan a `joshua-*`; `rv-coop` pasa a `joshua-coop`; `apps/larp` pasa a `apps/joshua-launcher` (paquete `joshua-launcher`, el ejecutable sigue siendo `JoshuaLauncher.exe`).
- **Sin cambios funcionales:** incluye todas las novedades y correcciones de la 1.2.0.
- **Logs y herramientas:** el filtro de diagnóstico pasa a `joshua=debug`; scripts, `xtask`, `tools`, workflows y documentación actualizados.
- **Política de assets:** añadidas `banner.png` e `icono.ico` como imágenes propias permitidas.

Archivo: `JoshuaLauncher.exe` — 157 635 584 bytes — SHA-256: `25D90CA00B07F2C738F16A535B4141E9A75A441FA67273DA2B4D04758784136E`.

## Notas de la versión 1.2.0

**Caché: PARTIAL.** Se añaden variantes nuevas del pase final y cambios de fidelidad; el resto de la caché de shaders y pipelines se reutiliza. Conserva `%LOCALAPPDATA%\JoshuaLauncher\cache`.

- **Joshua Menu (F2):** adaptación de Bogdy Menu con tema negro, blanco y rojo AMD, en español por defecto e inglés. Se abre con F2 y no se superpone con F10 ni con el panel F1.
- **Joshua Menu, encabezado y avisos:** encabezado limpio con solo **JOSHUA MENU** y **v1.0.0** uno al lado del otro; los avisos flotantes muestran **JOSHUA MENU** con el tema negro, blanco y rojo AMD y sin icono lateral.
- **F10 como único menú de ajustes:** escala de render (incluida **Calidad mejorada 0.73**), límite de fps, generación de fotogramas, efectos de pantalla opcionales, densidad de multitud y tráfico (0–150 %), controles e idioma (español e inglés).
- **Efectos de pantalla con variantes rápidas:** al desactivar viñeta o bordes oscuros se usa una variante precompilada del pase final, sin añadir una traducción más lenta.
- **F1 solo online / cooperativo:** el panel F1 conserva únicamente la pestaña Online; los trucos pasan a Joshua Menu (F2) y los ajustes a F10.
- **Apertura y cierre con mando:** **RB + Izquierda** abre Joshua Menu (F2), **RB + Derecha** abre Ajustes (F10, además de `View + Menu` y `LB + RB + View`) y **RB + Arriba** abre o cierra el panel Online (F1); **B** cierra Online y Ajustes. Se usa RB en lugar de LB para no activar la rueda de armas.
- **Fidelidad gráfica:** texturas del pool reiniciadas a ceros al descartarse, seguimiento de lecturas de mips aún sin enviar y mejoras de layout y muestreo de texturas.
- **Idiomas:** solo español (predeterminado) e inglés.
- **Atribuciones:** avisos de terceros actualizados en `THIRD_PARTY_NOTICES.md`, con las licencias MIT de Joshua Menu, Kerosene y ViceHook incluidas en el paquete.

Archivo: `JoshuaLauncher.exe` — 157 629 952 bytes — SHA-256: `B4F40AFA66A3705613BE31E15B9A84CFEAFC9080B3088C00F7F98FA67CCBE2CC`.
