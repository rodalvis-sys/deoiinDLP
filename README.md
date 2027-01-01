# deoiinDLP

Descargador de video y audio para Linux, con interfaz gráfica GTK4 escrita en Rust. Usa `yt-dlp` como motor (más de 1750 extractores), `aria2c` para descargas segmentadas y `ffmpeg` para unir y procesar los archivos.

![Icono de deoiinDLP](assets/icon-presentacion.png)

## Capturas

### Descargar

![Pestaña Descargar](docs/screenshots/descargar.png)

### Añadir descarga

![Ventana Añadir descarga](docs/screenshots/anadir.png)

### Historial

![Pestaña Historial](docs/screenshots/historial.png)

### Galletas

![Pestaña Galletas](docs/screenshots/galletas.png)

## Funciones

- **Video o audio**: mejor calidad en MP4 (y MKV), 1080p, 720p, 480p, 360p, **1440p**, **2160p**, MP3 192/320 kbps, M4A, Opus y FLAC.
- **Varios enlaces a la vez**: uno por línea, con cola y descargas simultáneas configurables (2 por defecto). También se pueden **arrastrar y soltar** enlaces o pegarlos desde el portapapeles con **Pegar enlaces**.
- **Selección de videos de una lista**: al expandir una lista se abre una ventana con **vista previa en miniatura** y casillas para elegir qué videos descargar (con botones para seleccionar todo o quitar la selección) antes de encolarlos. Las miniaturas se cargan en segundo plano y se guardan en caché.
- **Nombre, recorte y capítulos**: en Configuración se define la plantilla de nombre de archivo de `yt-dlp` (por ejemplo `%(uploader)s - %(title)s.%(ext)s`), un rango de recorte con `--download-sections` y la opción de separar en archivos por capítulos (`--split-chapters`, usando `%(section_number)02d` y `%(section_title)s`).
- **Límite de velocidad**: control numérico en Configuración que se traduce en `--limit-rate` (KiB/s; 0 lo desactiva).
- **Descargas programadas**: la ventana de añadir descarga permite indicar fecha y hora; el trabajo queda como **Programada** en la cola y empieza automáticamente al llegar el momento, incluso tras reiniciar la app.
- **Suscripciones**: la pestaña **Suscripciones** vigila canales o listas cada cierto número de horas. La primera comprobación registra los videos existentes sin descargarlos; las siguientes ponen en cola solo los nuevos, en una carpeta con el nombre de la suscripción y con la configuración actual. Se pueden activar, desactivar, comprobar a mano o eliminar.
- **Formato específico**: campo para indicar un ID de formato de `yt-dlp` (por ejemplo `137+140`).
- **Ver formatos disponibles**: analiza el enlace y muestra una tabla con IDs, resolución, códecs y tamaños.
- **Metadatos y subtítulos por defecto**:
  - Incrusta título, autor, descripción y fecha en el archivo.
  - Obtiene la miniatura antes de empezar la descarga para mostrarla en las descargas y el historial, y la incrusta en el archivo.
  - **Metadatos en español de YouTube**: si existe título o miniatura localizados en español, los usa en el nombre del archivo, los metadatos incrustados, la miniatura y el historial; si no existen, usa los datos originales. Se puede desactivar en las opciones avanzadas.
  - Descarga e incrusta subtítulos en español e inglés (manuales y automáticos) si existen. Los idiomas se pueden cambiar.
- **Galletas (cookies)**:
  - Desde un archivo `cookies.txt` en formato Netscape.
  - Extraídas directamente desde Firefox, Brave, Chrome, Chromium, Edge, Opera, Vivaldi o Whale, con perfil opcional.
- **aria2c incluido**: descarga segmentada con conexiones configurables.
- **Progreso en tiempo real**: porcentaje, tamaño descargado, velocidad, tiempo restante, estado de posprocesado, pausa, reanudación y cancelación con botones de icono.
- **Cola persistente**: las descargas en curso, en cola o pausadas se guardan en `~/.local/state/deoiindlp/queue.json`; al cerrar la aplicación o reiniciar el equipo se retoman automáticamente, continuando los archivos parciales con `yt-dlp --continue`.
- **Archivos existentes**: en Configuración se elige entre **saltar la descarga si el archivo existente es válido** (se comprueba con `ffprobe`; si es válido no se lanza `yt-dlp` ni se reprocesa el archivo, y si está vacío o dañado se vuelve a descargar una vez con `--force-overwrites`) o **sobrescribir y volver a descargar** siempre con `--force-overwrites` (equivale a empezar de cero, sin reanudar parciales).
- **Historial en SQLite**: estado, formato, fecha, ruta y miniatura de cada descarga; permite reproducir el archivo, abrir la carpeta, reintentar (solo si falló o se canceló), borrar entradas o limpiar todo. Los archivos que ya no existen aparecen tachados.
- **Errores detallados**: cuando una descarga falla, el botón **Ver detalles** (en la fila de la descarga y en el historial) muestra la salida completa de `yt-dlp` y permite copiarla con **Copiar**. En la lista se muestra un resumen traducido del error.
- **Notificaciones**: avisos del sistema al completar o fallar una descarga; al pulsar la notificación se enfoca la ventana. Se pueden desactivar en Configuración y no se envían cuando el archivo ya existía y se omitió la descarga.
- **Actualizar yt-dlp**: en Configuración → **Mantenimiento**, el botón **Actualizar yt-dlp** ejecuta `pipx upgrade yt-dlp` si viene de pipx, `yt-dlp -U` si es autocontenido o actualiza el paquete del sistema con `apt-get`, `dnf`, `pacman` o `zypper` (pidiendo permisos con `pkexec`). Muestra el progreso y el registro del comando y refresca el estado y las capacidades detectadas al terminar.
- **Listas de reproducción**: los enlaces de lista se expanden con `yt-dlp --flat-playlist` y cada elemento entra como un trabajo independiente en la cola, guardándose dentro de una subcarpeta con el nombre de la lista. En la lista de descargas los elementos de una misma lista se agrupan bajo un encabezado que se puede expandir o contraer; las descargas sueltas permanecen independientes. Los listados largos se procesan por separado y respetan las descargas simultáneas configuradas.
- **Configuración en caliente**: las opciones avanzadas (subtítulos, miniatura, metadatos, localización al español, SponsorBlock, aria2c, conexiones, descargas simultáneas, ID de formato, argumentos adicionales, qué hacer si el archivo ya existe y notificaciones al terminar) viven en una ventana de Configuración accesible con la tuerquita de la barra superior. Los cambios se guardan y se aplican a la cola actual: las descargas simultáneas empiezan a usarse de inmediato y los trabajos pendientes o pausados toman las nuevas opciones.
- **Opciones de `yt-dlp`**: SponsorBlock y un campo de argumentos adicionales para cualquier opción no expuesta en la interfaz.
- **Configuración persistente** en `~/.config/deoiindlp/settings.json`; las suscripciones se guardan en `~/.local/state/deoiindlp/subscriptions.json`.

## Requisitos

- `yt-dlp` en el `PATH`, `~/.local/bin` o `/usr/bin`, con un Python que tenga sus módulos de posprocesado y red:
  - `mutagen`: obligatorio para incrustar miniatura y metadatos en audio (Opus, MP3, FLAC, etc.).
  - `secretstorage`: necesario para leer cookies de navegadores Chromium en Linux.
  - Extras recomendados de `yt-dlp`: `certifi`, `websockets`, `brotli`, `pycryptodomex`, `requests`, `urllib3` y `yt-dlp-ejs`.
- `ffmpeg` y `ffprobe` (ambos suelen venir en el paquete `ffmpeg`).
- `node` 22 o superior para resolver los retos JavaScript de YouTube. La app comprueba la versión y, si es antigua, omite las opciones que no se puedan usar.
- GTK 4.10 o superior, SQLite 3 y glibc compatible con el binario (Ubuntu 24.04+ / Debian 13+ para el `.deb` actual).
- Opcional: `aria2c` (la AppImage y el .deb ya lo incluyen).
- Para la instalación automática: `pkexec` (polkit) y `xdg-utils`.

La barra lateral muestra el estado real de `yt-dlp` (versión y origen: pipx, sistema o autocontenido), `ffmpeg`, `ffprobe`, `node`, `aria2c` y los módulos Python. Si falta algo, aparece **Instalar requisitos**:

- Si `yt-dlp` viene de `pipx`, los módulos se instalan con `pipx inject yt-dlp ...` en su entorno y las herramientas con el gestor del sistema.
- Si `yt-dlp` es del sistema, los módulos se instalan como paquetes (`python3-mutagen`, `python3-secretstorage`, etc.) con `apt-get`, `dnf`, `pacman` o `zypper` y permisos de `pkexec`.

La instalación recomendada de `yt-dlp` con todas sus dependencias es:

```bash
pipx install "yt-dlp[default,secretstorage]"
```

Si ya estaba instalado, se pueden añadir los módulos que falten:

```bash
pipx inject yt-dlp mutagen secretstorage certifi websockets brotli pycryptodomex requests urllib3 yt-dlp-ejs
```

En instalaciones del sistema, los paquetes equivalentes de Ubuntu/Debian son `python3-mutagen` y `python3-secretstorage` (el paquete `yt-dlp` ya arrastra la mayoría de los extras).

## Instalación

### Paquete .deb (Ubuntu/Debian y derivados)

```bash
sudo apt install ./deoiindlp_0.1.0_amd64.deb
```

Luego abre **deoiinDLP** desde el menú de aplicaciones o ejecuta `deoiindlp`.

El paquete declara `ffmpeg`, `yt-dlp`, `python3-mutagen`, `python3-secretstorage`, `xdg-utils`, `ca-certificates`, `libgtk-4-1 (>= 4.10)`, `libsqlite3-0` y `libc6 (>= 2.39)`; `aria2` queda como recomendado. `node` 22+ no se declara como dependencia porque algunas distros empaquetan versiones anteriores; la app lo detecta y avisa si es antiguo. Por el requisito de glibc y GTK, está pensado para Ubuntu 24.04+ o Debian 13+.

### AppImage

```bash
chmod +x deoiinDLP-0.1.0-x86_64.AppImage
./deoiinDLP-0.1.0-x86_64.AppImage
```

La AppImage incluye su propio `aria2c` y `libsqlite3`, pero sigue usando las bibliotecas del sistema GTK 4.10+ y glibc, además de `yt-dlp`, `ffmpeg`, `ffprobe`, `node` 22+ y el Python con sus módulos. Al arrancar comprueba si faltan bibliotecas compartidas y lo avisa antes de fallar. La barra lateral y el botón **Instalar requisitos** diagnostican las herramientas y módulos Python que falten.

### Desde el código fuente

```bash
cargo build --release
./target/release/deoiindlp
```

## Verificar las descargas

Los archivos de la release están firmados con GPG. La clave pública está en [docs/deoiinDLP-release-key.asc](docs/deoiinDLP-release-key.asc), con huella:

```text
872D B0E6 6F79 E46C E402  B591 1C8E 022C BBD2 AF93
```

Descarga los archivos de la release (incluidos `SHA256SUMS`, `SHA256SUMS.asc` y los `.asc` de cada paquete) y comprueba las firmas:

```bash
gpg --import deoiinDLP-release-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
gpg --verify deoiindlp_0.1.0_amd64.deb.asc deoiindlp_0.1.0_amd64.deb
gpg --verify deoiinDLP-0.1.0-x86_64.AppImage.asc deoiinDLP-0.1.0-x86_64.AppImage
```

## Compilar los paquetes

```bash
./packaging/build-deb.sh
./packaging/build-appimage.sh
./packaging/sign-release.sh
```

Los artefactos y las firmas se guardan en `dist/`. Los scripts verifican con `ldd` que el binario y el `aria2c` empaquetado no tengan bibliotecas sin resolver. El script de la AppImage descarga `appimagetool` automáticamente si no lo encuentra. Herramientas de compilación: `cargo`, `dpkg-deb`, `gpg`, `sha256sum`, `curl` y `appimagetool`.

## Uso

1. En la pestaña **Descargar**, pulsa **Añadir descarga**.
2. Pega uno o varios enlaces, elige la carpeta de destino y el formato (video o audio).
3. Opcionalmente, pulsa la tuerquita **Configuración** de la barra superior para ajustar subtítulos, miniatura, metadatos, el uso de título y miniatura en español de YouTube, SponsorBlock, aria2c, descargas simultáneas, qué hacer si el archivo ya existe, notificaciones al terminar, plantilla de nombre, recorte, capítulos, límite de velocidad o argumentos de `yt-dlp`, o pulsa **Actualizar yt-dlp** en Mantenimiento; los cambios se guardan y afectan a la cola actual. Un enlace de lista de reproducción se expande elemento por elemento mostrando una ventana con casillas para elegir los videos y aparece agrupado con un encabezado que se puede expandir o contraer; la casilla de lista solo controla si un enlace de video que pertenece a una lista debe expandir toda la lista.
4. Si el sitio pide iniciar sesión, configura las cookies en la pestaña **Galletas**.
5. Pulsa **Descargar** en la ventana de añadir descarga. La ventana se cierra y la descarga aparece en la lista de la pestaña **Descargar**.

El historial y la configuración se guardan en:

- `~/.local/share/deoiindlp/history.db`
- `~/.config/deoiindlp/settings.json`

## Notas

- deoiinDLP no reimplementa `yt-dlp`: lo invoca como proceso externo, por lo que hereda todos sus sitios y opciones compatibles.
- Para YouTube, la localización al español se consulta a la búsqueda del sitio (solo en videos individuales) y se aplica con el título y la miniatura localizados cuando existen; si la consulta falla o el video no tiene esa localización, la descarga continúa con los datos originales.
- Si la extracción de cookies del navegador falla, cierra el navegador e inténtalo de nuevo, o usa un archivo `cookies.txt`.
- Los archivos JSON de cookies exportados por extensiones del navegador se convierten automáticamente al formato Netscape que requiere `yt-dlp`.
- Las cookies de YouTube exportadas a mano pueden caducar o ser rotadas por el navegador; en ese caso vuelve a exportarlas o usa la opción de leerlas directamente del navegador.
- Si un subtítulo no está disponible o el sitio limita su descarga, la descarga del video continúa y se incrustan los subtítulos que sí se hayan obtenido.
