# CIRCE

Interfaz de escritorio hecha con **Rust + [GPUI](https://gpui.rs)** (el framework de UI de Zed) inspirada en Ninite: eliges los programas esenciales que quieres y Circe los instala por ti con **winget**, sin descargar nada a mano.

**Versión 3.0: instalación real con winget + Plan B.** Antes de instalar, Circe consulta en winget qué versión se descargaría de cada app (y si ya está instalada) para que lo veas antes de continuar. Las apps que no están en el origen `winget` tienen **Plan B**: se instalan desde **Microsoft Store** o abren su **página oficial de descarga** en el navegador.

## Vista previa

| Catálogo | Búsqueda | Revisión de versiones |
| --- | --- | --- |
| ![Catálogo con iconos reales](docs/preview-catalogo.png) | ![Búsqueda tipo terminal](docs/preview-busqueda.png) | ![Revisión: versión a descargar, actualizaciones, ya instaladas y Plan B (Store / web oficial)](docs/preview-revision.png) |

| Instalación real | Resultado |
| --- | --- |
| ![Descargando e instalando una versión concreta](docs/preview-instalacion.png) | ![Instalación completada](docs/preview-finalizado.png) |

## Leyenda de apps ya instaladas

El catálogo te dice qué apps ya tienes instaladas:

- Al arrancar, Circe consulta en segundo plano `winget list --id <id> --exact` para cada app del catálogo (6 hilos, solo lectura) y lo guarda en caché (`%LOCALAPPDATA%\Circe\installed.tsv`) para que en el siguiente arranque los badges salgan al instante mientras se refresca.
- Las apps instaladas llevan un **check verde en la esquina del icono** y la leyenda `· INSTALADA vX.Y.Z` en la tarjeta, con su versión instalada.
- Además quedan **bloqueadas**: no se pueden marcar ni desmarcar, no cuentan en `N PROGRAMAS SELECCIONADOS` y `[ SELECCIONAR_TODO ]` las salta.
- En la cabecera del catálogo aparece el contador **`✓ N INSTALADAS`** (misma leyenda que el check de las tarjetas) y, mientras se detectan por primera vez, `DETECTANDO INSTALADAS…`.
- La revisión previa a instalar y la propia instalación actualizan este estado: si instalas algo, vuelve al catálogo y lo verás marcado como instalado con la nueva versión (y bloqueado).

## Cómo funciona el flujo

1. **Selección (catálogo)**: marca las apps que quieras y pulsa `INSTALAR N PROGRAMAS »`. Las ya instaladas se ven con el check verde y `· INSTALADA vX`, y no se pueden seleccionar ni cuentan en la selección.
2. **Revisión de versiones** (`./instalar --revisar`): se consulta en winget, para cada app seleccionada:
   - la **versión disponible que se descargaría** (`winget show --id <id> --exact`),
   - si ya está instalada y con qué versión (`winget list --id <id> --exact`).

   Cada fila muestra el id de winget, el estado y la versión, por ejemplo:

   | App | Estado | Versión |
   | --- | --- | --- |
   | Firefox | `YA INSTALADA Y ACTUALIZADA` | `v162.0.2` |
   | 7-Zip | `ACTUALIZAR (desde v26.05)` | `v26.06` |
   | Evernote | `DESCARGAR E INSTALAR` | `v11.48.3` |
   | WhatsApp | `Sin paquete en winget` | `—` |

   Nada se descarga todavía en este paso; puedes pulsar `[ VOLVER ]`. Las apps ya instaladas y actualizadas, o sin paquete en winget, se omiten automáticamente.
   Las apps sin paquete en `winget` muestran su **Plan B** en la misma fila:
   - **Microsoft Store** (WhatsApp, LINE, MusicBee, Perplexity/Comet): `DESCARGAR E INSTALAR (MICROSOFT STORE)` con su id de Store; se instala con `winget install --source msstore --id <id>` sin pedir administrador.
   - **Web oficial** (FileZilla, DaVinci Resolve, RustDesk, antivirus…): fila cian `PLAN B · ABRIR PÁGINA OFICIAL DE DESCARGA »`; al pulsarla (o el botón `ABRIR PLAN B (N WEB) »` si solo hay apps web) se abre la página oficial en el navegador.
3. **Instalación real** (`./instalar --en-curso`): por cada app instalable se ejecuta
   `winget install --id <id> --exact --source winget --silent --accept-package-agreements --accept-source-agreements --disable-interactivity --output-locale en-US` (o la variante `--source msstore` para las de Microsoft Store).
   La fila muestra en directo lo que va haciendo winget —`Encontrado en winget…`, `Descargando archivo.msi…`, `Instalador verificado…`, `Instalando… si Windows pide permisos, acepta el aviso`— con el tiempo transcurrido y barra animada; al terminar, `■ INSTALADO` (verde) o `× ERROR` con el mensaje de winget (rojo). `[ CANCELAR ]` mata el proceso de winget en curso (`taskkill /T /F`) y vuelve al catálogo.
4. **Resultado** (`./instalar --completado`): resumen con instalados / errores / omitidos por fila y `VOLVER AL CATÁLOGO »`.

> Algunos instaladores (MSI/exe de ámbito máquina) pedirán confirmación de administrador (UAC) o mostrarán su propio instalador; winget los lanza en silencio cuando el paquete lo permite. Si Windows muestra el aviso de UAC, acéptalo: hasta entonces la fila se queda en «Instalando… si Windows pide permisos, acepta el aviso». Las apps que se instalan por usuario (p. ej. Telegram, Discord, Zoom) no piden permisos.

### Cobertura de winget y Plan B

- **307 de 324 apps** tienen identificador real de winget (`src/winget.rs`, generado a partir de `winget search` y verificado con `winget show`). Las variantes AdoptOpenJDK 21/25 se instalan con **Eclipse Temurin** 21/25 (JRE/JDK) y VSTO Runtime con `Microsoft.VSTOR`.
- **4 apps** tienen **Plan B en Microsoft Store** (`src/fallback.rs`): WhatsApp (`9NKSQGP7F2NH`), LINE (`XPFCC4CD725961`), MusicBee (`9P4CLT2RJ1RS`) y Perplexity → Comet Browser (`XPFFVLPJRVQTKM`). Se revisan y se instalan con el origen `msstore` de winget; también se detectan como instaladas en el catálogo.
- **13 apps** tienen **Plan B web oficial** (sin instalador automático fiable: sus webs bloquean descargas automatizadas o son instaladores online con asistente): FileZilla, CCCP, DaVinci Resolve, Equalizer APO, Ghostscript, Resilio Sync, Avast, AVG, Spybot 2, Avira, Kaspersky, RustDesk y CDBurnerXP. En la revisión y en el resultado aparecen como fila cian clicable que abre la web oficial en el navegador.
- Las variantes de una misma familia (VC Redist x64/x86/arm64, .NET Desktop/ASP.NET/SDK/Runtime por versión, JDK/JRE por versión, Python, Node.js…) apuntan al paquete correspondiente de winget; winget elige el instalador adecuado para tu arquitectura.
- Alternativas descartadas para el Plan B: **Chocolatey/Scoop** (requieren instalar antes otro gestor y sus paquetes comunitarios también descargan de la web oficial), **descarga directa automática** (muchas de estas webs devuelven 403 a clientes que no son navegador, p. ej. FileZilla o CDBurnerXP) y **`winget download`** (solo guarda el instalador, no lo instala).

### Tema y controles (cyberpunk refinado)

- **Paleta**: negros violáceos + neones cian / magenta / amarillo / verde (`src/theme.rs`). Cian = interactivo, magenta = selección y acción principal, amarillo = actualizaciones, verde = éxito / winget real, rojo = error.
- **Tipografías**: `Segoe UI` para nombres y subtítulos; `Consolas` para etiquetas, contadores, botones y prompts de terminal.
- **Controles**: barra superior fija (marca · buscador centrado · chip `WINGET · REAL`) → barra lateral con las 20 categorías numeradas (`00`–`20`) → cabecera con contexto y `[ SELECCIONAR_TODO ]` → rejilla de tarjetas con icono real → barra inferior con resumen y acciones (`[ LIMPIAR ]`, `INSTALAR N PROGRAMAS »`).

## Catálogo: 324 programas en 20 categorías

| Categoría | Apps | Categoría | Apps |
| --- | ---: | --- | ---: |
| Navegadores | 12 | Redistribuibles VC++ | 16 |
| Mensajería | 16 | Java | 27 |
| Multimedia | 27 | Diseño e imagen | 17 |
| Documentos | 15 | Seguridad | 16 |
| Almacenamiento | 10 | Compresión | 5 |
| Desarrollo | 45 | Utilidades | 37 |
| .NET | 27 | Hardware y diagnóstico | 8 |
| Inteligencia artificial | 8 | Juegos | 9 |
| Productividad | 8 | Otros | 8 |
| Impresión 3D | 6 | Compartir archivos | 7 |

Incluye los 189 programas de la lista de referencia (Ninite) y 135 añadidos. **309 apps tienen icono real** (210 de Iconify + 99 favicons oficiales, PNG 128×128 en `assets/icons/`); 15 usan un monograma con su color de marca.

## Funcionalidad

- **Búsqueda con foco real**: por nombre o categoría, sin distinguir mayúsculas ni acentos (`diseno` → Diseño e imagen). `Esc` o `×` limpian.
- **Seleccionar todo / Quitar selección** sobre lo visible (categoría o resultados).
- **Selección inicial**: Firefox, 7-Zip, Evernote y Epic Games Launcher (las que ya estén instaladas se omiten y quedan bloqueadas).
- **Revisión antes de descargar**: versión disponible, actualización, ya instalada o no disponible, por app, con Plan B de Microsoft Store o web oficial cuando winget no tiene el paquete.
- **Instalación real con winget o Microsoft Store**, cancelable, con etapas en directo, reintentos ante Windows Installer ocupado (1618), detalle por fila y resultado final; las filas Plan B web abren su descarga oficial con un clic.
- **Ventana adaptativa** (hasta 1280×820, mínimo 940×620) y rejilla de 2–5 columnas.

## Requisitos

- Windows 10/11 (x64) con **winget** (App Installer). Comprueba con `winget --version`; si no lo tienes, instala *App Installer* desde Microsoft Store.
- Rust estable (probado con 1.101, edición 2024).
- No hace falta el Windows SDK: `tools/fxc.exe` + `.cargo/config.toml` (`GPUI_FXC_PATH`) permiten compilar GPUI 0.3.

## Ejecutar

```powershell
cargo run
```

La primera compilación tarda unos minutos (compila GPUI). Después es rápida.

Tests (ids únicos, selección inicial y conteos por categoría):

```powershell
cargo test
```

## Estructura

```
Cargo.toml            Dependencias (gpui 0.3, gpui_platform 0.3) y perfiles
.cargo/config.toml    GPUI_FXC_PATH -> tools/fxc.exe
src/
  main.rs             Entidad `Circe`, catálogo, revisión de versiones, instalación real con winget / Microsoft Store y Plan B
  catalog.rs          Categorías, struct `Software`, 324 apps y tests
  winget.rs           Mapa app-id -> id real de winget (307 apps; archivo generado)
  fallback.rs         Plan B para apps sin winget: Microsoft Store o página oficial de descarga
  icons.rs            AssetSource + mapa id -> PNG incrustado (archivo generado)
  theme.rs            Paleta cyberpunk: colores, `tint()` y `glow()`
assets/icons/         Iconos PNG 128×128 de las apps (309 archivos)
docs/                 Capturas de la interfaz
tools/fxc.exe         Shader compiler del Windows SDK (para compilar GPUI)
```

### Cómo está implementado

- **Entidad `Circe`** (GPUI): estado `phase` (`Catalog → Review → Installing → Finished`), `install_items` (una entrada por app seleccionada con `winget`, `review`, `status`, `message`), `installed` (id → versión instalada, para la leyenda del catálogo), `pulse` para animar barras, tareas vivas (`scan_task`, `review_tasks`, `install_task`, `pulse_task`) y `current_pid` (PID de winget en curso para poder cancelar).
- **Detección de instaladas**: `start_installed_scan()` lanza 6 hilos que ejecutan `winget list --id <id> --exact` por cada id de winget único y van dejando los resultados en un búfer compartido; una tarea ligera los aplica cada 150 ms al mapa `installed`, guarda la caché y repinta. Se agrupan las apps que comparten paquete (familias) para no consultar dos veces el mismo id.
- **Fuentes (`Source`)**: `Source::for_app(id)` decide de dónde sale cada app: `Winget(id)` si está en `winget.rs`; si no, `Store(id)` o `Web(url)` según `fallback.rs` (Plan B). El muestreo de instaladas (`start_installed_scan`), la revisión (`resolve_package` → `resolve_winget` / `resolve_store`) y la instalación (`install_args`) usan esa fuente; las de Store se consultan e instalan con `--source msstore` y las `Web` nunca se intentan instalar: su fila abre la web oficial con `cx.open_url`.
- **Revisión**: `start_review()` crea una tarea ligera por app (escalonadas de 4 en 4). Cada una llama a `resolve_package()` en un hilo aparte mediante `run_blocking()` (un pequeño `Future` que envuelve un `std::thread` y despierta al executor de GPUI al terminar), así la UI nunca se bloquea. `resolve_winget()` ejecuta `winget show` (parsea `Version:`) y `winget list` para saber si ya está instalada (`Ready` / `Update` / `Installed` / `Unavailable`); `resolve_store()` hace lo mismo contra `--source msstore` (versión vacía si Store responde `Unknown`, se completa al instalar).
- **Instalación**: `start_install()` recorre en segundo plano las apps instalables y lanza `winget_install()` (proceso con `CREATE_NO_WINDOW`, salida en inglés con `--output-locale en-US`). Un par de hilos van leyendo stdout/stderr en directo (`pump_winget` → `winget_stage`) y dejan la etapa actual en `WingetProgress`; `pulse_task` la copia cada 60 ms a la fila con el tiempo transcurrido. `classify_install()` decide éxito / ya actualizada / error y extrae el mensaje. Al terminar pasa a `Finished`.
- **Windows Installer ocupado (código 1618)**: si `winget` falla con «Installer failed with exit code: 1618» (otra instalación MSI en curso), Circe espera 6 s y lo reintenta hasta 2 veces mostrando `Windows Installer ocupado (1618) · reintentando en N s…`. Si sigue fallando, la fila explica que hay otra instalación en curso y que cierra el instalador o el aviso de permisos de Windows (o reinicia) antes de reintentar. Un aviso de UAC que quedó colgado de una instalación MSI cancelada (p. ej. `consent.exe` + `msiexec` de sesión 0) bloquea todas las instalaciones MSI hasta responderlo o reiniciar.
- **Cancelar**: `cancel_to_catalog()` suelta las tareas (dejan de actualizar la UI) y mata el árbol de procesos de winget con `taskkill /PID <pid> /T /F`. Conviene no cancelar mientras hay un aviso de permisos (UAC) de un instalador MSI esperando respuesta: si se mata winget en ese momento, Windows Installer puede quedarse bloqueado (código 1618) hasta reiniciar.
- **Iconos**: `app_icon()` pinta `img("icons/<id>.png")` si `icons::icon_png(id)` existe (el `AssetSource` `CirceAssets` sirve los bytes con `include_bytes!`) y, si no, un monograma con el color de marca.

## Añadir apps o mejorar la integración

- **Nueva app**: añade una línea a `SOFTWARE` en `src/catalog.rs` y, si quieres que se pueda instalar, su id de winget en `src/winget.rs` (o vuelve a generar el mapa). Para el icono, deja un PNG en `assets/icons/<id>.png` y añade su rama en `src/icons.rs`.
- **Ideas siguientes**: descarga directa automática para las apps con Plan B web que publiquen URL estable (p. ej. RustDesk o Ghostscript vía GitHub Releases), usar el origen `msstore` también como alternativa para apps de winget que fallen, permitir elegir versión con `winget show --versions`, o instalación en paralelo.

## Notas

- **Errores 1618 de Windows Installer**: si la fila muestra `Otra instalación está en curso (código 1618…)`, Windows Installer está ocupado por otra instalación MSI (o por un aviso de permisos que quedó colgado). Cierra ese instalador o aviso; si persiste, cierra Circe, reinicia Windows y vuelve a intentarlo. Circe ya reintenta automáticamente un par de veces antes de rendirse.
- `tools/fxc.exe` se extrajo del paquete oficial *Windows SDK for Windows Store Apps Tools* (Windows SDK 10.0.26100). Si prefieres usar el fxc de un SDK instalado, borra la sección `[env]` de `.cargo/config.toml` y define `GPUI_FXC_PATH` apuntando a tu `fxc.exe`.
- Con el toolchain GNU es normal ver un warning del linker (`multiple non-default manifests`); es inofensivo.
