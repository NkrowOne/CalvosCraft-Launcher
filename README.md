<p align="center">
  <img src="public/img/calvoscraft-logo.png" width="380" alt="CalvosCraft Launcher" />
</p>

# CalvosCraft Launcher

Launcher oficial de escritorio para **CalvosCraft** (`minecraft.calvos.gg`), construido en **Rust + Tauri v2 + React** para consumir lo mínimo de RAM mientras juegas a Minecraft.

## Características

- **Actualizaciones automáticas**: instala el modpack oficial (Minecraft 26.3, Fabric 0.20.1 y Java 25) y las nuevas versiones del propio launcher. Cada descarga se comprueba con su huella y se repite si llega dañada. Si la web no responde, se juega con lo que ya está instalado.
- **Cuentas**:
  - **Microsoft**: conexión mediante un código, sin contraseña para el servidor.
  - **CalvosCraft**: nombre y contraseña para quienes no tienen Minecraft Java, con dos recorridos: «Iniciar sesión» y «Registrarse». El launcher guarda los datos y el servidor los comprueba al entrar; no hay ninguna otra consulta, para que nadie pueda averiguar cuentas ajenas ni probar contraseñas. Si el servidor no acepta la cuenta, el launcher explica el motivo y permite corregirla.
  - Las contraseñas y las sesiones se guardan cifradas en el ordenador, con una clave propia de cada equipo.
- **Skins**: colección con vista en 3D. Se añaden varios archivos a la vez y se cambia de una a otra con un clic. Los demás jugadores las ven en el servidor.
- **Portada**: novedades del servidor, que se leen de `public/novedades.json` en `main`, sin publicar una versión nueva.
- **Si el juego falla**: causa probable, cómo resolverlo e informe para pedir ayuda.
- **Calidad gráfica**: tres niveles en Ajustes, sin tener que cambiar las opciones una a una. «Alta calidad» descarga y activa los shaders BSL.
- **Extras**: shaders, texturas y mods de Modrinth, o desde un archivo. Los mods se instalan junto con los que necesitan. Cada uno se puede activar o desactivar sin eliminarlo.
- **Amigos**: una lista propia, guardada en el ordenador, que muestra quién está en el servidor, y los jugadores con los que has coincidido a menos de 4 chunks.
- **Durante la partida**: el launcher se cierra cuando aparece el juego y vuelve al salir. En Ajustes se puede indicar que no vuelva; entonces no queda nada abierto.
- **Discord**: acceso directo desde el menú lateral.
- **Portada animada**: cuatro vistas de la ciudad por capas, cada una de día y de noche, con haces de luz, nubes, partículas y grano. Es de día de 7:00 a 19:30 en horario de invierno y de 7:00 a 21:00 en el de verano, según el reloj del ordenador (`src/lib/daytime.ts`). Se detiene en segundo plano y mientras se juega, respeta la opción de reducir movimiento del sistema y se puede desactivar en Ajustes. Las imágenes se generan con `web/portada/crear_launcher.py`, del repositorio Calvoscraft.
- **Apertura del juego**: al pulsar «Jugar», la vista avanza hacia la ciudad mientras una línea dorada muestra el avance real (mods, Java, Minecraft e inicio) y se turnan los consejos de `src/lib/tips.ts`. Termina con el mismo dibujo con el que empieza la pantalla de carga del juego, que genera `herramientas/generar_carga.py`, del repositorio Calvoscraft.

## Instalación rápida en Windows (sin firma ni permisos de administrador)

Abre **PowerShell** y ejecuta:

```powershell
irm https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/installer/Instalar-CalvosCraft-Launcher.ps1 | iex
```

También tienes el instalador `.exe` (NSIS por usuario), portable `.zip`, `.dmg` para macOS y `.AppImage` / `.deb` para Linux en [Releases](https://github.com/NkrowOne/CalvosCraft-Launcher/releases).

## Canales de actualización

En **Ajustes > Actualizaciones** se elige qué versiones recibe el launcher:

- **Estable**: la última versión publicada para todos.
- **Beta**: la más alta de todas, sea de prueba o estable. Al volver a **Estable** se conserva la beta instalada hasta que se publique una versión estable posterior.

Para publicar una beta:

1. Pon la versión, por ejemplo `1.2.0-beta.1`, en `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` y `package.json`, y actualiza los archivos `.lock`.
2. En GitHub, abre **Releases > Draft a new release**, crea la etiqueta `v1.2.0-beta.1` y marca **Set as a pre-release**.
3. Al publicarla, GitHub compila los archivos y los añade. Las etiquetas con guion nunca llegan al canal estable.

Las siguientes pruebas son `-beta.2`, `-beta.3`, etc. La versión definitiva es `v1.2.0`, y la reciben también quienes usan la beta.

## Identificador de Microsoft

Para el inicio de sesión con Microsoft, el launcher necesita un identificador propio. Mientras no exista, usa el de otro launcher (PollyMC), que puede dejar de funcionar en cualquier momento.

1. En [entra.microsoft.com](https://entra.microsoft.com), abre **App registrations > New registration**, llama a la aplicación «CalvosCraft Launcher» y elige un tipo de cuenta que admita cuentas personales de Microsoft.
2. En **Authentication > Advanced settings**, activa **Allow public client flows** y guarda. No hace falta ninguna dirección de redirección.
3. Copia el **Application (client) ID** y solicita el acceso a Minecraft en [aka.ms/mce-reviewappid](https://aka.ms/mce-reviewappid). Mojang revisa a mano [todas las aplicaciones nuevas](https://help-redesign.zendesk.com/hc/en-us/articles/38994884924941-Java-Edition-Game-Service-API-Review-or-Application-Process).
4. Cuando lo aprueben, guarda el identificador en GitHub: **Settings > Secrets and variables > Actions > Variables**, con el nombre `MICROSOFT_CLIENT_ID`. La siguiente versión que publiques ya lo llevará. No es un secreto.

## Firma en Windows

Las versiones, también las betas, se firman con un certificado «Open Source Code Signing» de [Certum](https://www.certum.eu) cuando la variable `FIRMA_CERTUM` del repositorio vale `true` (**Settings > Secrets and variables > Actions > Variables**).

1. Publica la etiqueta como siempre. GitHub compila los archivos y deja la versión en borrador.
2. En Windows, abre **SimplySign Desktop** y conéctate con el código de la aplicación del móvil.
3. Abre **PowerShell** y ejecuta:

```powershell
irm https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/installer/Firmar-Version.ps1 | iex
```

La orden firma el programa, el desinstalador y el instalador, sustituye los archivos del borrador, comprueba su huella y publica la versión. Necesita [GitHub CLI](https://cli.github.com) con la sesión iniciada (`gh auth login`). La clave no sale de Certum: ni el repositorio ni la orden guardan contraseñas o códigos.

El actualizador del launcher comprueba la huella SHA-256 que calcula GitHub al subir cada archivo, así que no necesita otra firma. Al compilar a mano (**Actions > Run workflow**), todo el proceso se prueba con un certificado temporal.

Responsable del código, de las versiones y de la firma: Eduardo Rubio (`@NkrowOne`). Todas las versiones se compilan con GitHub Actions a partir de una etiqueta de este repositorio (`.github/workflows/release.yml`).

## Privacy Policy

CalvosCraft Launcher does not collect telemetry, analytics, or personal tracking data. Account tokens and offline credentials are stored strictly locally on the user's machine. Network requests are made solely to official game/community services (`minecraft.calvos.gg`, Mojang/Microsoft Authentication, Fabric Meta, Adoptium, Modrinth, MineSkin, and GitHub Releases for updates).

## Maintainer

- **Developer / Maintainer**: Eduardo Rubio (`@NkrowOne`)
- **Contact**: `nkrowone@gmail.com`

## Licencia

Distribuido bajo licencia [MIT](LICENSE).
