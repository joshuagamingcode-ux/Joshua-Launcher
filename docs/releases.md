# Versiones y notas de publicación

**Joshua Launcher** publica sus versiones en la página de *Releases* de GitHub del proyecto. Todas las notas de versión y este documento se escriben en español.

## Numeración y estado

Las versiones siguen `MAJOR.MINOR.PATCH`:

- **PATCH:** correcciones y ajustes pequeños sin cambios de formato ni de caché.
- **MINOR:** funciones nuevas compatibles, como ajustes gráficos, Joshua Menu o perfiles de escalado.
- **MAJOR:** cambios que rompen la compatibilidad con ajustes, perfiles o caché anteriores.

La versión actual es **1.1.0**. El siguiente hito planificado es **1.2.0**, centrado en fidelidad gráfica, variantes rápidas del pase final, densidad de multitud y tráfico, Joshua Menu (F2) y la limpieza del menú F10. Hasta validar esa versión en juego se mantiene la 1.1.0 como versión publicada.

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

## Estado de la versión 1.2.0 (en preparación)

Cambios ya integrados en el código y pendientes de validación en juego:

- **Joshua Menu (F2):** adaptación de Bogdy Menu con tema negro, blanco y rojo AMD, en español por defecto e inglés. Se abre con F2 y no se superpone con F10 ni con el panel F1.
- **F10 como único menú de ajustes:** escala de render (incluida **Calidad mejorada 0.73**), límite de fps, generación de fotogramas, efectos de pantalla opcionales, densidad de multitud y tráfico (0–150 %), controles e idioma (español e inglés).
- **Efectos de pantalla con variantes rápidas:** al desactivar viñeta o bordes oscuros se usa una variante precompilada del pase final, sin añadir una traducción más lenta.
- **F1 solo online / cooperativo:** el panel F1 conserva únicamente la pestaña Online; los trucos pasan a Joshua Menu (F2) y los ajustes a F10.
- **Apertura con mando:** **RB + Izquierda** abre Joshua Menu (F2), **RB + Derecha** abre Ajustes (F10) y **RB + Arriba** abre o cierra el panel Online (F1). Se usa RB en lugar de LB para no activar la rueda de armas.
- **Joshua Menu:** encabezado limpio con solo el nombre y la versión, y avisos flotantes con el nombre «Joshua Menu» y el tema negro, blanco y rojo AMD.
- **Fidelidad gráfica:** texturas del pool reiniciadas a ceros al descartarse, seguimiento de lecturas de mips aún sin enviar y mejoras de layout y muestreo de texturas.
- **Idiomas:** solo español (predeterminado) e inglés.
- **Atribuciones:** avisos de terceros actualizados en `THIRD_PARTY_NOTICES.md`, con las licencias MIT de Joshua Menu, Kerosene y ViceHook incluidas en el paquete.

La publicación de la versión 1.2.0 queda pendiente de que el usuario valide en juego el rendimiento, la fidelidad visual, Joshua Menu (F2), el panel Online (F1) y los ajustes (F10).
