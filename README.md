<p align="center">
  <img src="public/img/logo.webp" width="380" alt="CalvosCraft Launcher" />
</p>

# CalvosCraft Launcher

Launcher oficial de escritorio para **CalvosCraft** (`calvos.gg`), construido en **Rust + Tauri v2 + React** para consumir lo mínimo de RAM mientras juegas a Minecraft.

## Características

- **Actualización automática del modpack**: descarga y verifica (SHA-512 en paralelo) el modpack oficial de CalvosCraft (Minecraft 26.3 + Fabric 0.20.1 + Java 25 gestionado automáticamente). Nunca borra tus shaders, texturas ni mods opcionales.
- **Acceso sin complicaciones**:
  - **Cuenta de Microsoft**: inicio de sesión seguro mediante código de dispositivo (entra directo al servidor sin contraseña).
  - **Cuenta CalvosCraft (sin Microsoft)**: guarda tu usuario y contraseña una sola vez en el launcher y entra automáticamente al servidor sin escribir `/login` ni pasar por la pantalla de contraseña. Permite cambiar tu nombre cuando quieras.
- **Skin 3D interactiva (visible por todos)**: sube cualquier archivo `.png` (64×64) o copia la skin de cualquier jugador oficial, elige brazos Clásico/Fino y el servidor la aplica automáticamente vía SkinRestorer para que la vean todos (Java y Bedrock).
- **Shaders (Iris), Texturas y Mods Opcionales**: buscador integrado de Modrinth + importación local `.zip`/`.jar` + activación en 1 clic para Iris Shaders, filtrando solo complementos de cliente que no afectan al servidor.
- **Ajustes y consola en vivo**: selector de RAM automático según tu equipo, resolución, entrada directa al servidor, botón de reparar modpack y registro en tiempo real.

## Instalación rápida en Windows (sin firma de Microsoft)

Para instalarlo en tu usuario sin permisos de administrador ni el aviso de SmartScreen de ejecutables sin firmar, abre **PowerShell** y ejecuta:

```powershell
irm https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/installer/Instalar-CalvosCraft-Launcher.ps1 | iex
```

También dispones del instalador `.exe` (NSIS por usuario), versión portable `.zip`, `.dmg` para macOS y `.AppImage` / `.deb` para Linux en la pestaña [Releases](https://github.com/NkrowOne/CalvosCraft-Launcher/releases).

## Desarrollo local

```bash
npm install
npm run tauri dev
```

Para compilar instaladores multiplataforma, crea y sube una etiqueta `v1.0.0`:

```bash
git tag v1.0.0
git push origin v1.0.0
```
