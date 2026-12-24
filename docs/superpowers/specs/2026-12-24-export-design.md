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
2. **`motor-player` (programa).** El juego exportado. Abre la carpeta `data/` que tiene al lado.
3. **`motor-export` (biblioteca).** Prepara y escribe la exportación. La usan Studio y `motor-cli`.
   No depende de la ventana ni de la GPU.

## Qué se entrega

Siempre un `.zip`. Si el sistema elegido es el del ordenador, además la carpeta ya descomprimida,
para probarlo al momento. El `.zip` guarda los permisos de ejecución, que se perderían al
preparar en Windows un juego para Linux o macOS.

```text
Nova-Windows.zip   Nova/{Nova.exe, data/…, LICENSES.txt, LEEME - README.txt}
Nova-Linux.zip     Nova/{Nova.x86_64, data/…, LICENSES.txt, LEEME - README.txt, icon.png}
Nova-macOS.zip     Nova/{Nova.app, LEEME - README.txt}
                   Nova.app/Contents/{MacOS/Nova, Info.plist, Resources/{data/…, icon.icns, LICENSES.txt}}
```

`data/` es un proyecto normal (`proyecto.orbit`, escenas, elementos compartidos, `assets/`): el
programa lo lee con `DirSource`, igual que Studio. No hay un formato de paquete nuevo. Se copia una
lista cerrada, nunca la carpeta entera; ideas, notas para la IA, claves y ajustes no están en ella.

- **Escenas:** todas las del proyecto y su archivo de elementos compartidos (`use`). Sin
  `proyecto.orbit`, la escena abierta y las que alcanza con `goto`. Se copia el texto sin las líneas
  de comentario; no pasa por el serializador, que redondea a 4 decimales y cambiaría el juego.
- **Detienen la exportación**, diciendo cuál y qué hacer: una escena con errores; un `goto` a una
  escena que no existe; una escena con un nombre que el juego no admite (`nivel 1.dsl`), que hay
  que cambiar; un archivo que falta.
- **Mayúsculas:** los nombres se comparan letra a letra con los de la carpeta (`Hero.png` no vale por
  `hero.png`, que en Linux es otro), y dos que solo cambian en mayúsculas se rechazan.
- **Imágenes y modelos:** los que nombra el texto de las escenas o de los elementos, también dentro
  de reglas (`p(x img(...))`, `spawn`). Lo demás de `assets/` no se copia. Se limpian: a los PNG se
  les quitan los textos y EXIF, y a los `.glb` los `extras`, los nombres de imágenes y lo mismo
  en sus PNG y JPEG, porque hay programas que guardan ahí la ruta del archivo original.
- **`exportar.orbit`**, en la carpeta del proyecto: título e identificador del juego; el icono se
  guarda al lado como `exportar.png`. Se crean al exportar por primera vez y se recuerdan para la
  siguiente. El título es texto libre y va aparte del nombre de `proyecto.orbit`. En `data/`,
  `exportar.orbit` marca además la carpeta como hecha por Orbit Engine.
- **Nombre de archivo:** el título sin los caracteres que algún sistema no admite, ni puntos o
  espacios al final, ni nombres reservados (`CON`). Si no queda nada, `Juego`.

## El programa

- Título e icono del juego; ventana de 1280×720, F11 o Alt+Intro para pantalla completa.
- Se ve igual que en el Play de Studio: mismo bucle, marcador, letra (Inter pasa a `motor-player`) y
  cámara. En 3D, arrastrar gira la cámara y la rueda acerca, como en Play.
- **Esc** (o Start en el mando) detiene el juego y muestra Continuar, Pantalla completa, Empezar de
  nuevo y Salir; siempre, aunque el juego use esas teclas, para que se pueda salir. Al ganar o
  perder, Jugar otra vez y Salir. Se usan con teclado, ratón y mando. F5 los hará editables.
- Textos en español si el sistema está en español; si no, en inglés.
- **Partidas:** `<datos del usuario>/OrbitEngine/games/<nombre>-<identificador>/saves`, en
  `%APPDATA%`, `~/Library/Application Support` o `~/.local/share`. El identificador evita que dos juegos con el
  mismo nombre se mezclen y se conserva al exportar otra versión. Aparte de las del Play de Studio.
- Si falta `data/`, casi siempre es que se abrió dentro del `.zip`: lo dice y pide descomprimirlo.
- `--headless --ticks N --inputs … [--saves dir]` juega sin ventana y escribe lo mismo que
  `motor-cli run`: es la prueba de que se comporta igual. En Windows, el programa no abre consola:
  el texto se ve al redirigirlo a un archivo.

## Los tres sistemas desde cualquiera

La instalación trae `players/{windows,linux,macos}/`, cada uno con su programa y su `LICENSES.txt`
(licencia y avisos de Orbit Engine y de todo lo que lleva dentro). Exportar copia; no compila. Se
buscan junto al ejecutable, en `../Resources` (macOS) o en `../share/orbit-engine` (Linux), o donde
diga `ORBIT_PLAYERS_DIR`. Windows y Linux: x86_64. macOS: Apple Silicon e Intel.

- **Windows:** el icono, el nombre y la descripción se cambian dentro del `.exe` (`editpe`, también
  desde Linux y macOS).
- **Linux:** un ejecutable no lleva icono: se ve en la ventana (en X11) y va suelto como `icon.png`.
- **macOS:** Apple Silicon no abre un programa cuya firma no cuadra con sus archivos.
  `players/macos` es un `.app` completo, firmado sin identidad (ad hoc). Al exportar se
  vuelve a escribir `CodeResources` y, en la parte de Apple Silicon y en la de Intel, se cambian las
  huellas de `Info.plist` y `CodeResources`. En Rust y desde cualquier sistema. CI lo comprueba con
  `codesign --verify --strict` en un Mac con juegos exportados desde los tres. `CFBundleIdentifier`
  lleva el identificador del juego.
- **Sin firma de pago**, el sistema del jugador avisa la primera vez: Windows, "Más información >
  Ejecutar de todas formas" (con el Control inteligente de aplicaciones activado no deja); macOS,
  Ajustes > Privacidad y seguridad > Abrir igualmente. Lo dice Studio al exportar y también
  `LEEME - README.txt`, porque quien lo necesita es quien juega. Firmar juegos necesita cuentas de
  pago: es decisión del dueño y queda fuera. Si algún día se notariza Studio, Apple puede
  rechazar el `.app` ad hoc que lleva dentro: habrá que firmarlo y volver a firmar al exportar.
- Si falta un `players/<sistema>`, Studio muestra ese sistema apagado y dice por qué.

Los instaladores de Linux y Windows necesitan el programa de macOS, que solo se compila en un Mac,
y al revés: `release.yml` compila primero los tres y los reparte.

## Errores

Cada uno dice qué pasó y qué hacer: lo que detiene la exportación (arriba), icono que no es PNG,
carpeta sin permiso, disco lleno, título vacío. Con cambios sin guardar, Studio ofrece **Guardar y
exportar**; una escena sin archivo se guarda antes.

Si ya hay una exportación, Studio pregunta antes de reemplazarla y `motor-cli export` falla salvo con
`--replace`. Se prepara todo en una carpeta temporal al lado y se cambia al final, así que un
fallo no estropea la anterior. Una carpeta sin la marca de Orbit Engine no se reemplaza nunca. Si no
se puede reemplazar porque el juego está abierto, se dice.

## Pruebas

- Unidad: qué se incluye y qué no (elementos compartidos, archivos que solo usan las reglas), nombres,
  mayúsculas, avisos, reemplazo, PNG y `.glb` limpios, firma e icono.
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
