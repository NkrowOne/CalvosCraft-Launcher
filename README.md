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

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Committers and Reviewers**: `@NkrowOne` (Calvos Inc. maintainers).
- **Approvers**: `@NkrowOne`.
- **Build & Signing**: All official releases are built exclusively from tagged commits in this repository via GitHub Actions (`.github/workflows/release.yml`).

## Privacy Policy

CalvosCraft Launcher does not collect telemetry, analytics, or personal tracking data. Account tokens and offline credentials are stored strictly locally on the user's machine. Network requests are made solely to official game/community services (`minecraft.calvos.gg`, Mojang/Microsoft Authentication, Fabric Meta, Adoptium, Modrinth, MineSkin, and GitHub Releases for updates).

## Licencia

Distribuido bajo licencia [MIT](LICENSE).
