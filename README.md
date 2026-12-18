# Joshua Launcher

**Joshua Launcher** es un proyecto personal ajustado para **AMD Radeon RX 9060 XT
16 GB (RDNA 4)**. Ejecuta la versión de Xbox Series del juego en un PC con Windows a partir de **tu propia
copia**, sobre [larp](https://github.com/gamingwithhomie/larp) v1.3.0, con lanzador, overlay, menú de trucos,
herramientas y trabajo de rendimiento AMD en **un solo programa, `JoshuaLauncher.exe`**.

> **Este repositorio no contiene archivos, código ni recursos del juego.** Necesitas tu propia copia del
> juego. El proyecto no está afiliado ni respaldado por el desarrollador o la distribuidora del juego.
> Se distribuye bajo licencia GPL-3.0-or-later; los créditos y avisos de terceros están en
> [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) y [LICENSE](LICENSE).

## Novedades principales

- **Estética negra, blanca y roja AMD** en el lanzador, el menú de ajustes F10, el overlay F3 y Joshua Menu
  (F2), inspirada en AMD Software: Adrenalin Edition.
- **Ajustes gráficos en F10** (único menú de ajustes):
  - **Escalado y rendimiento:** FSR 4.1.2, FSR 3.1, Intel XeSS, DLSS (en NVIDIA) y perfiles de escala de
    render, entre ellos **Calidad mejorada (0.73)**, pensado para zonas densas de tráfico y policía a 1440p.
  - **Límite de fps:** 30, 40, 60, 120, 240 o **Sin límite** (`LARP_FRAME_RATE=0`); con XeFG 2x, 60 mostrados
    equivalen a 30 reales.
  - **Generación de fotogramas:** FSR FG (2x), XeFG de Intel (2x), MVFG propio de 2x a 6x y DLSS FG en NVIDIA.
  - **Frame Warp (experimental):** reproyección tardía propia para el giro de cámara (stick derecho o ratón),
    sin runtime de NVIDIA. Usa la velocidad de giro de los últimos fotogramas para prever la cámara del
    siguiente y tuerce la escena justo antes de mostrarla; la interfaz se dibuja encima sin moverse. Funciona
    con **XeFG 2x**: además de la imagen se deforman la cámara, la profundidad y los vectores de movimiento que
    recibe XeFG, para que los fotogramas generados hereden el adelanto. Se activa en F10 → Fotogramas →
    Latencia (`frame_warp` / `LARP_FRAME_WARP=1`). Se apaga con generadores distintos de XeFG y necesita la
    interfaz en planos propios; oculta parte de la latencia de giro, no la de clic o acciones.
  - **Efectos de pantalla opcionales:** desenfoque de fondo, viñeta, bordes oscuros y bruma de calor. Al
    desactivar viñeta o bordes oscuros se usa una **variante precompilada del pase final** (sin ese efecto),
    no una traducción más lenta, para no perder rendimiento.
  - **Densidad de multitud y tráfico:** 0 %–150 % en vivo (100 % = normal). Bajar la densidad reduce IA,
    simulación y dibujado en zonas concurridas.
  - **Idioma:** español por defecto e inglés.
- **Joshua Menu (F2):** menú de trucos moderno basado en **Bogdy Menu / Kerosene** (MIT) con el tema de
  Joshua Launcher, en español por defecto e inglés. Solo para modo historia sin conexión. Incluye dinero y
  banco, vehículos, armas, jugador, mundo, herramientas de sandbox, teletransporte, hora y clima, efectos
  visuales, inspector de NPC y más.
- **F1 solo para online / cooperativo** y **F3 para el panel de rendimiento**.
- **Fidelidad gráfica:** texturas del pool de alias reiniciadas a ceros cuando el juego las descarta,
  lectura de mips aún sin enviar desde memoria de subida, layout correcto para texturas 3D gruesas y
  sesgo de LOD/anisotropía para una imagen más nítida.
- **Un solo archivo:** `JoshuaLauncher.exe` incluye el lanzador, el motor y, en la versión de publicación,
  el runtime D3D12 Agility SDK, FidelityFX, DLSS, los shaders de reemplazo y Joshua Menu, que se extraen
  junto al ejecutable en el primer inicio.

## Rendimiento

El objetivo de ajuste en un RX 9060 XT es **≥30 fps reales / 60 mostrados** con el perfil **Calidad mejorada
(0.73)** en zonas de tráfico y policía, con margen de GPU para los picos. Las pruebas de referencia del motor
base están en [docs/bench-2026-12-06.md](docs/bench-2026-12-06.md) y las de la fase de rendimiento en
[docs/bench-2026-12-17-rendimiento.md](docs/bench-2026-12-17-rendimiento.md).

- **Shaders de reemplazo optimizados:** el conjunto incluye 22 reemplazos optimizados del conjunto `replace`
  de VIctory Bogdy 2.4.0 (sondas GI en pantalla, SSS y temporal, máscaras de material, PBR diferido, terreno,
  follaje, pelo, nubes, niebla volumétrica, composición del desenfoque de fondo, iluminación por mosaicos —con
  los 4 shaders de vértice adaptados a la etapa de rectángulos de esta capa—, mallas de peatones, etc.) y las
  sombras solares en cascada con un port estructurado (`CS_ShadowRenderTiledCascades`, de 1,97 a 0,28 ms por
  fotograma en la RX 9060 XT). En una escena de calle con ~7.000 dibujos por fotograma (1440p, FSR 4.1.2
  Calidad mejorada 0.73, XeFG 2x), el trabajo de la cola gráfica baja de **27,9 a 25,9 ms por fotograma**
  (−2,0 ms, −7 %); en una vista limitada por GPU se pasa de 29,7 fps de media a 30,0 fps estables.
- **Memoria virtual:** 32 GB o más. El lanzador la comprueba y ofrece configurarla; con menos, el juego puede
  ralentizarse o cerrarse en zonas densas y deja de conservar pipelines en caché entre inicios.

Ajustes que más ayudan cuando baja el rendimiento:

1. **Densidad de multitud y tráfico** al 50–75 % en F10 → Multitud y tráfico.
2. **Calidad mejorada (0.73)** o un perfil inferior en el lanzador/F10 → Escalado.
3. Desactivar **desenfoque de fondo** o **bruma de calor**; la viñeta y los bordes oscuros apenas cambian
   el coste de GPU.

Sobre escalado: en la RX 9060 XT el pase de **FSR 4.1.2** cuesta ~1,2 ms por fotograma real a 1440p y el de
**FSR 3.1** ~0,8 ms; el uso total de GPU con FSR 3.1 fue parecido, así que FSR 4 sigue siendo el predeterminado
por su nitidez. Si necesitas margen, prueba FSR 3.1 o un perfil de escala inferior.

## Requisitos

- Windows 10/11 de 64 bits.
- Tu propia copia de la versión Xbox Series del juego (compilación 1.0.2.1).
- GPU AMD Radeon recomendada (probado en RX 9060 XT 16 GB); también funciona en otras GPU D3D12.
- 16 GB de RAM o más (32 GB recomendados) y memoria virtual de Windows de 32 GB o más.

## Inicio rápido

1. Descarga `JoshuaLauncher.exe` y ejecútalo.
2. En el primer inicio, el asistente (español/inglés) comprueba Windows, la GPU, el controlador, la memoria
   y el archivo de paginación, y te guía para elegir el ejecutable del juego.
3. Elige el perfil de escalado y pulsa jugar. El primer arranque compila shaders y pipelines; los
   siguientes son más rápidos.

Los datos, ajustes y perfiles se guardan en `%LOCALAPPDATA%\JoshuaLauncher`, separados de larp y de otros
forks. La caché de shaders y pipelines se guarda por defecto en
`%LOCALAPPDATA%\JoshuaLauncher\cache`.

## Controles en el juego

| Tecla | Acción |
|---|---|
| **F1** | Menú online / cooperativo de Joshua Launcher |
| **F2** | Joshua Menu: menú de trucos (modo historia) |
| **F3** | Panel de rendimiento |
| **F10** | Menú de ajustes de larp / Joshua Launcher |
| **F8** | Auto-centrado de cámara del vehículo (si está activado) |

Con mando: **RB + Izquierda** abre Joshua Menu (F2), **RB + Derecha** abre Ajustes (F10, además de **View + Menu** y **LB + RB + View**) y **RB + Arriba** abre o cierra el panel Online (F1); **B** también cierra Online y Ajustes. Se usa RB en lugar de LB para no activar la rueda de armas.

## Archivos y carpetas

- `%LOCALAPPDATA%\JoshuaLauncher\launcher.txt`: opciones del lanzador.
- `%LOCALAPPDATA%\JoshuaLauncher\data\<id del título>\settings.ini`: ajustes de F10 (también exportables e
  importables desde el propio menú).
- `%LOCALAPPDATA%\JoshuaLauncher\overlay.txt`: ajustes del overlay.
- `%LOCALAPPDATA%\JoshuaLauncher\logs\launcher-output.txt`: registro de la última partida.
- `%LOCALAPPDATA%\JoshuaLauncher\cache`: caché de shaders, pipelines y DirectStorage.
- `<carpeta de Joshua Launcher>\mods\JoshuaMenu`: datos y traducciones de Joshua Menu; el ejecutable se
  extrae automáticamente desde el propio `JoshuaLauncher.exe` en el primer inicio.

## Compilación

Requisitos: Rust estable (toolchain del repositorio) y Visual Studio Build Tools con el compilador MSVC.

```powershell
$env:JOSHUA_BUNDLE_DIR = 'D:\Games\Proyecto-Joshua-Launcher\bundle'
Remove-Item Env:JOSHUA_VERSION -ErrorAction SilentlyContinue
cargo build --release -p joshua-launcher
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\deploy-local.ps1
```

La carpeta `bundle` (D3D12, fsr, dlss, shader-replace y mods) queda fuera del repositorio y se incrusta en
el ejecutable durante la compilación. El código fuente de Joshua Menu se mantiene fuera del repositorio, en
`D:\Games\Proyecto-Joshua-Launcher\joshua-menu`, y se compila con su `build.bat` (MSVC); el resultado se
copia a `bundle\mods\JoshuaMenu.asi`.

## Estructura del repositorio

- `apps/joshua-launcher`: ejecutable `JoshuaLauncher.exe` (lanzador, línea de comandos y carga de mods).
- `crates/joshua-shader`: traductor de shaders GFX10 a DXIL.
- `crates/joshua-gpu`: host D3D12, barreras, texturas, mips, pipelines, overlay y RV/cooperativo.
- `crates/joshua-hle`: implementación de APIs de consola, ajustes, entrada, hooks y trucos antiguos.
- `crates/joshua-game`, `crates/joshua-core`, `crates/joshua-formats`, `crates/joshua-loader`, `crates/joshua-pipeline`:
  base del motor y utilidades.
- `locales`: catálogos en español e inglés.
- `docs`: documentación y variables de entorno.
- `THIRD_PARTY_NOTICES.md`: avisos y atribuciones de terceros.

## Créditos y licencias

- Motor base: [larp](https://github.com/gamingwithhomie/larp) v1.3.0, GPL-3.0-or-later, con el trabajo de
  ReVictory-RDNA3, y los proyectos de los que desciende, entre ellos
  [VIctory](https://github.com/Marvisak/VIctory), Darner y XCL.
- Puertos y correcciones de rendimiento/fidelidad de **VIctory Bogdy 2.4.0** (GPL-3.0-or-later) y de los
  proyectos citados en `THIRD_PARTY_NOTICES.md`.
- **Joshua Menu** es una adaptación para Joshua Launcher de **Bogdy Menu** de ByBogdy, basado a su vez en
  **Kerosene** de ACDevkit y colaboradores (MIT), usando **ViceHook** de 0x000NULL (MIT). Las licencias
  originales se conservan en la carpeta de Joshua Menu y en `THIRD_PARTY_NOTICES.md`.
- Joshua Launcher se distribuye bajo GPL-3.0-or-later. Consulta [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
  para el detalle de todos los componentes y sus licencias.

## Estado

Versión actual del proyecto: **1.3.1** (incluye todo lo de la 1.3.0: fidelidad, bloque de rendimiento en ciudad con
shaders de reemplazo optimizados, y añade Frame Warp experimental con integración en XeFG 2x para el giro de
cámara). Incluye fidelidad gráfica, los efectos
opcionales con variantes rápidas del pase final, la densidad de multitud y tráfico, Joshua Menu (F2), la apertura
con mando y la limpieza del menú F10. Las notas de versión se publican en español; consulta
[docs/releases.md](docs/releases.md).
