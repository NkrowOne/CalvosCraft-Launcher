<p align="center">
  <img src="public/img/calvoscraft-logo.png" width="380" alt="CalvosCraft Launcher" />
</p>

# CalvosCraft Launcher

Launcher oficial de escritorio para **CalvosCraft** (`minecraft.calvos.gg`), construido en **Rust + Tauri v2 + React** para consumir lo mínimo de RAM mientras juegas a Minecraft.

## Características

- **Actualización automática del modpack y del launcher**: descarga y verifica (SHA-512 en paralelo) el modpack oficial de CalvosCraft (Minecraft 26.3 + Fabric 0.20.1 + Java 25 gestionado automáticamente) y actualiza el propio launcher cuando sale una nueva versión. Nunca borra tus shaders, texturas ni mods opcionales.
- **Acceso sin complicaciones**:
  - **Cuenta de Microsoft**: inicio de sesión seguro mediante código de dispositivo (entra directo al servidor sin contraseña).
  - **Cuenta CalvosCraft (sin Microsoft)**: crea tu cuenta una sola vez en el launcher y se registra/sincroniza automáticamente en `minecraft.calvos.gg` sin escribir `/register` ni `/login`.
- **Biblioteca de Skins 3D (visible por todos)**: guarda múltiples skins, renómbralas y cámbialas en 1 clic con visor 3D interactivo; el servidor las aplica vía SkinRestorer para que las vean todos (Java y Bedrock).
- **Shaders (Iris), Texturas y Mods Opcionales**: buscador integrado de Modrinth + importación local `.zip`/`.jar` + activación en 1 clic en `iris.properties`, filtrado solo a complementos de cliente.
- **Música de inicio integrada y acceso rápido a archivos**: pista ambiental AAC-LC al 80% con fade de 0,6 s, controles de volumen/silencio y botón directo a la carpeta de archivos del juego.

## Instalación rápida en Windows (sin firma ni permisos de administrador)

Abre **PowerShell** y ejecuta:

```powershell
irm https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/installer/Instalar-CalvosCraft-Launcher.ps1 | iex
```

También tienes el instalador `.exe` (NSIS por usuario), portable `.zip`, `.dmg` para macOS y `.AppImage` / `.deb` para Linux en [Releases](https://github.com/NkrowOne/CalvosCraft-Launcher/releases).

## Identificador de Microsoft

Para el inicio de sesión con Microsoft, el launcher necesita un identificador propio. Mientras no exista, usa el de otro launcher (PollyMC), que puede dejar de funcionar en cualquier momento.

1. En [entra.microsoft.com](https://entra.microsoft.com), abre **App registrations > New registration**, llama a la aplicación «CalvosCraft Launcher» y elige un tipo de cuenta que admita cuentas personales de Microsoft.
2. En **Authentication > Advanced settings**, activa **Allow public client flows** y guarda. No hace falta ninguna dirección de redirección.
3. Copia el **Application (client) ID** y solicita el acceso a Minecraft en [aka.ms/mce-reviewappid](https://aka.ms/mce-reviewappid). Mojang revisa a mano [todas las aplicaciones nuevas](https://help-redesign.zendesk.com/hc/en-us/articles/38994884924941-Java-Edition-Game-Service-API-Review-or-Application-Process).
4. Cuando lo aprueben, guarda el identificador en GitHub: **Settings > Secrets and variables > Actions > Variables**, con el nombre `MICROSOFT_CLIENT_ID`. La siguiente versión que publiques ya lo llevará. No es un secreto.

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Committers and Reviewers**: `@NkrowOne` (Calvos Inc. maintainers).
- **Approvers**: `@NkrowOne`.
- **Build & Signing**: All official releases are built exclusively from tagged commits in this repository via GitHub Actions (`.github/workflows/release.yml`).

## Privacy Policy

CalvosCraft Launcher does not collect telemetry, analytics, or personal tracking data. Account tokens and offline credentials are stored strictly locally on the user's machine. Network requests are made solely to official game/community services (`minecraft.calvos.gg`, Mojang/Microsoft Authentication, Fabric Meta, Adoptium, Modrinth, MineSkin, and GitHub Releases for updates).

## Licencia

Distribuido bajo licencia [MIT](LICENSE).
