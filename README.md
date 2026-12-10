# BitChord Desktop (Rust + Tauri 2 for Windows)

Reconstrucción nativa en **Rust + Tauri 2** de [BitChord-Desktop-Revived](https://github.com/Bntagaaa/BitChord-Desktop-Revived) enfocada en Windows 10/11, manteniendo su estética inspirada en Apple Music (*Visual Astra*), su arquitectura modular y sus atajos de teclado.

## Estado actual — Fases 1, 2, 3, 4 y 5 completadas

- **Workspace Rust modular:**
  - `crates/bitchord-core`:
    - **Fase 1:** Cliente InnerTube (`WEB_REMIX`) para YouTube Music (Home, New/Explore, Búsqueda con filtros y sugerencias, Álbumes, Playlists, Artistas y Radio `RDAMVM`), `StreamResolver` con ruta rápida `VISIONOS` sin BotGuard + fallback `ANDROID_VR`, `QueueManager`, motor de audio nativo (`Symphonia` + `CPAL`/WASAPI + normalización + *prefetch*) y `SettingsStore`.
    - **Fase 2:** `LyricsService` (letras sincronizadas palabra por palabra vía `LyricsPlus` + fallback `LRCLIB`, traducción por lotes y romanización), `ArtworkPaletteExtractor` (paleta de 6 colores elevada estilo `DesktopArtworkMesh`) y `DiscordRpcManager` (IPC nativo por *named pipe* `\\.\pipe\discord-ipc-*`).
    - **Fase 3:** `LibraryDb` en **SQLite** embebido (`rusqlite`: historial, Me Gusta, playlists locales/importadas, descargas, carpetas locales, estadísticas de **BitChord Replay** y backup/restauración JSON portátil), autenticación YouTube Music con firma **`SAPISIDHASH`** + importación de cookies desde Edge/Chrome/Brave/Firefox descifradas con **Windows DPAPI** + AES-256-GCM, `DownloadManager` con reproducción 100% offline desde disco, `LocalMusicManager` (`lofty` + *file watcher* `notify`) e importador de playlists públicas de **Spotify** (`SpotifyImporter`).
    - **Fase 4:** Motor de video unificado — resolución de **Music Videos** MP4/H.264 (`VISIONOS` + `ANDROID_VR`) con selector de calidad (`360p`–`1080p`) sincronizados al reloj maestro de audio WASAPI en Rust, y `MotionMediaService` para **Apple Artist Motion** (banners HLS en bucle + *wordmark* transparente del artista) y **Animated Album Artwork**.
    - **Fase 5:** **AutoMix AI** (`automix.rs`: análisis BPM/onset, clave armónica Camelot `1A`–`12B`, planificador de transiciones y mezclador dual-deck con *bass-swap* RBJ en tiempo real), **Ecualizador paramétrico/gráfico de 10 bandas** (`audio/dsp.rs`: filtros RBJ biquad, 10 presets, preamp, bass boost, ancho estéreo M/S y limitador suave), **Host de Módulos JS en sandbox** (`modules.rs` sobre **`rquickjs`** con límites de 16 MB / 256 KB), **Scrobbling Last.fm (MD5) y ListenBrainz** cifrado con **DPAPI** (`scrobbler.rs`), **Cross Control** servidor LAN HTTP + WebSocket con PIN de 6 dígitos y remoto móvil embebido (`cross_control.rs`), y **Listen Together** salas sincronizadas Host/Guest vía WebSocket (`listen_together.rs`).
  - `crates/bitchord-windows`: Integración nativa Win32/WinRT (`DWMWA_USE_IMMERSIVE_DARK_MODE`, esquinas redondeadas, *Mica Backdrop*, **SMTC** y criptografía **DPAPI** `CryptProtectData`/`CryptUnprotectData`).
  - `src-tauri`: Shell Tauri 2 sin bordes, comandos IPC tipados, eventos en tiempo real de reproducción y descargas, y modos de ventana dinámica **Mini Player** (`Ctrl+M`) y **Picture-in-Picture 16:9** (`Ctrl+P`, *always-on-top*).
- **UI estilo Apple Music / Visual Astra (`ui/`):**
  - Paletas exactas de BitChord (`Dark`, `Pitch Black`, `Light` y `System` con acento rosa `#FA586A` / `#CD3659`), barra de título Windows 11, *Floating Player* / *Top Player*, *Sidebar* colapsable, *Up Next* (`Ctrl+Q`), *Quick Search* (`Ctrl+K`) y atajos (`Ctrl+/`).
  - **Now Playing a pantalla completa** con **Dynamic Mesh Gradients**, selector **Song / Video** + resolución, **Animated Album Artwork**, layouts **Classic Split** / **Centered-to-Split**, letras palabra por palabra, **Mini Player** (`Ctrl+M`) y **Picture-in-Picture** (`Ctrl+P`).
  - **Studio & Mix (`StudioPage`):** consola interactiva para **AutoMix AI** (Deck A/B + puntuación Camelot), **Ecualizador 10 bandas**, editor/ejecutor **QuickJS**, **Cross Control LAN** y **Listen Together**.
  - **Páginas de artista** con banner animado **Apple Artist Motion**, **Biblioteca completa**, **Downloads** offline, **BitChord Replay** y **Settings** (incluyendo cuenta Google DPAPI, Video & Motion, Discord RPC, Last.fm/ListenBrainz y backup JSON).

## Requisitos para compilar en Windows

1. **Rust** (`rustup` con toolchain `stable-x86_64-pc-windows-msvc`) + Visual Studio Build Tools (C++).
2. **Node.js 20+** (`npm`).
3. **WebView2 Runtime** (preinstalado en Windows 10/11).
4. **Tauri CLI v2**:
   ```powershell
   cargo install tauri-cli --version "^2"
   ```

## Desarrollo y compilación en Windows

```powershell
.\scripts\dev-windows.ps1 -Mode dev
.\scripts\dev-windows.ps1 -Mode build
```

## Hoja de ruta

- **Fase 1 (Completada):** Base visual Apple Music/BitChord, ventana Windows Mica, InnerTube (Home/New/Search/Album/Artist/Radio), motor de audio WASAPI + Symphonia, cola, `Ctrl+K`, `Ctrl+/` y SMTC.
- **Fase 2 (Completada):** *Dynamic Mesh Gradients*, letras sincronizadas palabra por palabra + traducción/romanización + *offset*, reproductor a pantalla completa (*Classic* y *Centered-to-Split*), *Mini Player* (*always-on-top*) y Discord Rich Presence por IPC local.
- **Fase 3 (Completada):** SQLite local, autenticación Google (`SAPISIDHASH` + importación de cookies DPAPI), importador de playlists de Spotify, biblioteca local (`lofty` + *file watcher*), descargas offline, *BitChord Replay* y backup/restauración JSON.
- **Fase 4 (Completada):** Motor de video unificado (*Music Videos* sincronizados al audio WASAPI, *Apple Artist Motion* + *wordmark*, *Animated Album Artwork* y ventana *Picture-in-Picture* 16:9 `Ctrl+P`).
- **Fase 5 (Completada):** AutoMix AI (análisis BPM/Camelot + mezclador dual-deck *bass-swap*), ecualizador 10 bandas RBJ, host de módulos JS (`rquickjs`), Last.fm / ListenBrainz, *Cross Control* LAN y *Listen Together* WebSocket.

## Licencia

Distribuido bajo **GNU General Public License v3.0** (`LICENSE`), respetando la licencia y atribución del proyecto original BitChord / BitChord-Desktop-Revived.
