# Exportar el juego (F1): diseño

Fecha: 2026-12-24 · Hoja de ruta: F1 · Se construye a mano, fuera de la automatización.

## Qué consigue la persona

En Studio pulsa **Exportar juego…**, elige nombre, icono, sistema y carpeta, y recibe un `.zip` que
otra persona descomprime y abre con doble clic, sin Studio, Rust, internet ni cuenta. Lo mismo
desde la terminal: `motor-cli export`.

## Piezas

1. **`motor-player` (biblioteca).** Lo que comparten el Play de Studio y el juego exportado: el
   bucle de pasos fijos y la cámara que sigue al jugador (`PlayLoop`), teclado, ratón y mando
   (`Pressed`, `Gamepads`), el marcador (`hud`) y la ventana con wgpu y egui (`Screen`). Sonido,
   menús y cámaras se añaden aquí. Un paso del juego es `motor_core::project::game_tick`, también
   para `motor-cli run` y `simulate`.
2. **`motor-player` (programa).** El juego exportado. Abre la carpeta `game/` que tiene al lado.
3. **`motor-export` (biblioteca).** Prepara y escribe la exportación. La usan Studio y `motor-cli`.
   No depende de la ventana ni de la GPU.

## Qué se entrega

Siempre un `.zip`. Si el sistema elegido es el del ordenador, además la carpeta ya descomprimida,
para probarlo al momento. El `.zip` guarda los permisos de ejecución, que se perderían al
preparar en Windows un juego para Linux o macOS.

```text
Nova-Windows.zip   Nova/Nova.exe            Nova/game/…  Nova/LICENSES.txt
Nova-Linux.zip     Nova/Nova                Nova/game/…  Nova/LICENSES.txt
Nova-macOS.zip     Nova.app/Contents/MacOS/Nova, Info.plist, Resources/{game/…,icon.icns,LICENSES.txt}
```

`game/` es un proyecto normal (`proyecto.orbit`, escenas, `assets/`): el programa lo lee con
`DirSource`, igual que Studio. No hay un formato de paquete nuevo.

- **Escenas:** todas las del proyecto. Sin `proyecto.orbit`, la escena abierta y las que alcanza
  con `goto`. Se leen y se vuelven a escribir con el serializador, así que los comentarios se
  quedan fuera. Una escena con errores detiene la exportación y se dice cuál es.
- **`proyecto.orbit`:** el nombre elegido, la escena de inicio, `keep` y `autosave`.
- **Imágenes y modelos:** solo los que usa alguna entidad o un elemento que se usa. Si falta uno, se
  detiene y se dice cuál y en qué escena. A los PNG se les quitan los textos y datos EXIF: hay
  programas que guardan ahí la ruta del archivo original.
- **Nunca:** `ideas`, notas para la IA, claves ni ajustes. Se copia una lista cerrada, no la carpeta.

## El programa

- Título e icono del juego; ventana de 1280×720, F11 o Alt+Intro para pantalla completa.
- Se ve igual que en el Play de Studio: mismo bucle, marcador y cámara. En 3D, arrastrar gira
  la cámara y la rueda acerca, como en Play.
- **Esc** (o Start en el mando) detiene el juego y muestra Continuar, Pantalla completa, Empezar de
  nuevo y Salir. Al ganar o perder, Jugar otra vez y Salir. Se usan con teclado, ratón y mando. F5
  los hará editables.
- Textos en español si el sistema está en español; si no, en inglés.
- **Partidas:** `<datos del usuario>/<juego>/saves` (`%APPDATA%`, `~/Library/Application Support`,
  `~/.local/share`). Aparte de las del Play de Studio.
- Si falta `game/`, casi siempre es que se abrió dentro del `.zip`: lo dice y pide descomprimirlo.
- `--headless --ticks N --inputs … [--saves dir]` juega sin ventana y escribe lo mismo que
  `motor-cli run`: es la prueba de que se comporta igual.

## Los tres sistemas desde cualquiera

La instalación trae `players/{windows,linux,macos}/`, cada uno con su programa y su `LICENSES.txt`
(licencia y avisos de Orbit Engine y de todo lo que lleva dentro). Exportar copia; no compila.

- **Windows:** el icono se cambia dentro del `.exe` (`editpe`, también desde Linux y macOS).
- **macOS:** Apple Silicon no abre un programa cuya firma no cuadra con sus archivos. El programa
  va firmado sin identidad (ad hoc) y al exportar se recalculan las dos huellas que
  cambian (`Info.plist` y la lista de archivos), en Rust y desde cualquier sistema. CI lo comprueba
  con `codesign --verify --strict` en un Mac.
- **Sin firma de pago**, Windows y macOS avisan la primera vez que se abre un juego descargado.
  Studio lo dice al exportar y la guía explica cómo abrirlo. Firmar necesita cuentas de pago:
  es decisión del dueño y queda fuera.
- Si falta un `players/<sistema>`, Studio muestra ese sistema apagado y dice por qué.

Los instaladores de Linux y Windows necesitan el programa de macOS, que solo se compila en un Mac,
y al revés: `release.yml` compila primero los tres y los reparte.

## Errores

Cada uno dice qué pasó y qué hacer: escena rota, archivo que falta, icono que no es PNG, carpeta sin
permiso, disco lleno, nombre vacío. Si ya hay una exportación, se pregunta antes de reemplazarla.
Se prepara en una carpeta temporal al lado y se cambia al final, así que un fallo no estropea la
anterior. Una carpeta que no hizo Orbit Engine no se reemplaza nunca.

## Pruebas

- Unidad: qué se incluye y qué no, nombres, avisos, reemplazo, PNG limpio, firma y icono.
- CI, en los tres sistemas: cada uno exporta Nova y el minijuego para los tres; otro trabajo sin el
  repositorio ni Orbit Engine los abre en su sistema, juega con un guion y compara con
  `motor-cli run`; también abre la ventana.
- A mano en Linux: exportar Nova desde Studio con el ratón, copiarlo solo a otra carpeta, jugar,
  guardar, cerrar y continuar.

## PR

1. Bucle compartido (este diseño incluido). 2. El programa. 3. `motor-export`, `motor-cli export`
y CI. 4. Instaladores. 5. Studio, guías y README.

## Fuera

Firma con cuenta, instaladores del juego, un solo archivo, web y móvil (F19), menú de opciones
(F26). En 3D la cámara no sigue al jugador, como hoy en Play: llega con #59.
