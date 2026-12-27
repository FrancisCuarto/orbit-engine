# F2 — Audio del juego, primera entrega

Estado: diseño. Parte del roadmap de paridad con Godot
(`2026-12-18-godot-parity-roadmap.md`, F2, **primera entrega**). Se apoya en F3 (reglas) y en el
bucle de Play compartido de F1 (`motor-player`, #91). Las decisiones de este documento son del
planificador; el dueño delegó las decisiones de diseño (roadmap, sección 8).

## Intención

Que un juego suene: música de fondo, un golpe al hacerse daño, una campanita al coger una moneda. Se
escribe en la escena, se elige y se escucha en Studio sin escribir nada, y suena igual en Play y en
el juego exportado.

## Qué hay hoy

- Nada suena. `list_assets` y Studio solo conocen `.png` y `.glb`.
- La simulación ya emite `SimEvent` y `PlayLoop::advance` (`motor-player`, #91) devuelve **todos**
  los eventos de los pasos dados, pensado para esto.
- `camera(...)` y `shake(...)` son el modelo de una acción cosmética: la regla solo emite un evento.

## Objetivos

- Música de escena que se repite: `scene isla music=tema.ogg vol=0.6`.
- Acción de regla `sound(salto.ogg [vol=0.8])`.
- Sonidos automáticos, sin reglas: `sfx(jump=salto.ogg land=caer.ogg hurt=ay.ogg [vol=0.8])`.
- Archivos `.ogg` (Vorbis) y `.wav` en `assets/`, con su duración en `list_assets`.
- Studio: importar, elegir y escuchar sonidos, y ajustar su volumen, sin escribir DSL.

## No objetivos (por ahora)

- Sonido según la posición (`at=self`, distancia, izquierda y derecha): segunda entrega.
- Volumen general, de música y de efectos para quien juega: F26.
- `.mp3`, `.flac`, Opus; grabar o editar sonidos; fundidos entre músicas; sonidos en bucle que no
  sean la música; parar o cambiar la música desde una regla (se cambia con la escena).
- Sonido al morir o al ganar: ya se puede con `on dead(...) -> sound(...)`.

## Antiobjetivos

- Que cambie una escena sin sonido: su texto y su simulación son los de hoy, byte a byte.
- Que el sonido cambie el juego. La simulación solo emite `Sound`; nadie le contesta.
- Que un juego no abra, se congele o falle porque no hay altavoces, falta un archivo o está roto.
- Que oír algo dependa de instalar una biblioteca en el ordenador de quien juega.

## Enfoques considerados

1. **`kira` o `rodio` con sus opciones de siempre.** Descodifican con `symphonia`, que es MPL-2.0, y
   la hoja de ruta (1.7) solo admite MIT, Apache-2.0, BSD y zlib. Descartado.
2. **`rodio` con `lewton` y `hound`, y `cpal` como salida en los tres sistemas.** Licencias bien. Pero en
   Linux `cpal` enlaza siempre ALSA: compilar pide `libasound2-dev` y un juego exportado **no
   abriría** donde falte `libasound.so.2`. Descartado en Linux.
3. **(Elegido) `rodio` (mezcla, bucle, volumen, `lewton` y `hound`) y dos salidas:** `cpal` en Windows
   y macOS, y en Linux el crate `pulseaudio` (MIT, Rust puro), que habla por un socket con PulseAudio
   o PipeWire. No enlaza nada: sin servidor de sonido, silencio y el juego sigue.

Probado el 2026-12-24 en Linux con un programa de 80 líneas: `.wav` y `.ogg` suenan y se repiten, soltar
el reproductor los calla, sin servidor devuelve un error al momento, un `.ogg` cortado o con basura
da error sin pánico, y `ldd` solo muestra `libc`, `libm` y `libgcc_s`. Las dependencias de Windows y
macOS se revisaron por licencia, pero ahí **no se ha oído nada todavía**.

## Diseño

### DSL

```text
scene isla mode=2d bg=#87ceeb music=tema.ogg vol=0.6
def heroe @rect(1,1) img(heroe.png) sfx(jump=salto.wav land=caer.wav hurt=ay.wav vol=0.8) +dyn +col +ctrl_basic
on touch(:heroe :moneda) -> destroy(other), sound(moneda.wav vol=0.5)
```

- **`music=<archivo> [vol=<0..1>]`** en `scene`, después de `bg`. `vol` por defecto 1 y no se escribe.
  En un parche, `music=` reemplaza archivo y volumen (sin `vol=`, 1); `vol=` solo cambia el
  volumen de la música que haya, y sin música es un error; `music=none` la quita.
- **`sound(<archivo> [vol=<0..1>])`**, acción de regla.
- **`sfx(...)`** en `def`, `e` y `p`, después de `mdl(...)`: al menos uno de `jump=`, `land=`, `hurt=`, y
  `vol=` común. Se escribe en ese orden. `sfx(...)` reemplaza el anterior entero; `-sfx` lo quita. En una
  copia es una diferencia más, como `img`.
- **Archivos:** ruta relativa a `assets/`, con las reglas de `img(...)`, terminada en `.ogg` o `.wav`.
  Que el archivo exista no se comprueba al leer la escena, igual que una imagen.
- **Tipos** (`types.rs`): `Sound { file: String, vol: f32 }` para la música y la acción;
  `Sfx { jump, land, hurt: Option<String>, vol: f32 }`.

### Simulación

`SimEvent::Sound { file: String, vol: f32 }`. En la segunda entrega ganará la posición. Se emite:

- **`sound(...)`**: cuando la regla se ejecuta.
- **`jump`**: en el paso en que el controlador salta de verdad.
- **`land`**: en el paso en que un cuerpo `+dyn` toca suelo tras caer a **2 unidades/s o más** (unos
  0,2 de altura). Así no suena al empezar la escena, al andar entre dos bloques ni en cada paso.
- **`hurt`**: cuando pierde vida de verdad (no mientras es invulnerable).

Con `sfx` en el `World`, las partidas guardadas lo tratan como a `img`: nada cambia en F8.

### Archivos y agentes

- `AssetKind::Sound` y `AssetInfo.seconds`. `sound_seconds(archivo)` lee la duración de las cabeceras y
  del final, sin descodificar ni cargar el archivo entero (Studio mira la carpeta cada segundo).
  WAV: PCM o coma flotante de 32 bits. OGG: solo Vorbis; Opus da `None`.
- `list_assets`: `salto.wav sound 0.4s`, o `x.ogg invalid sound`.
- `simulate` lista `sound(salto.wav)` y al final `; missing sounds: x.ogg` si algún sonido de la escena
  no está o no sirve. Es como un agente, que no oye, se entera.
- `get_entity`: ` sfx=jump:salto.wav,hurt:ay.wav`. `inspect_world_summary`: ` music:tema.ogg`.
- `apply_patch` mide 2897 bytes y un test la limita a 3000: el límite sube **una vez**, a 3250, para F2.
  Mientras Play no suene lleva "Not played yet", como se hizo con las cámaras.

### `motor-audio`

Crate nuevo. Depende de `motor-core` y `rodio`. Una pieza, `Audio`:

- `frame(world, events)`, una vez por fotograma de Play: pone, cambia o quita la música de
  `world.config.music` y lanza los `Sound`. La misma música en la escena siguiente **no se corta**.
- `set_paused`, `stop`, `set_dir`, y `listen(archivo, vol)` para el ▶ de Studio.
- **Nunca falla ni bloquea.** La salida se abre en otro hilo la primera vez que algo tiene que sonar: un
  juego sin sonido no toca la tarjeta. Si no se abre, los sonidos se descartan.
- El mismo archivo dos veces en un fotograma suena una; como mucho 32 efectos a la vez.
- `Audio::offline()` da la mezcla como un iterador de muestras: los tests comprueban qué
  suena, y cuánto, sin tarjeta de sonido y sin molestar a nadie.

### Studio

- **Importar…** y soltar archivos aceptan `.ogg` y `.wav`; **Archivos** muestra la duración y **▶**.
- **Música**, en Escena, debajo de Controles: archivo, **▶** y volumen en %.
- **Sonidos** en el inspector y en Elementos: Al saltar, Al caer al suelo, Al recibir daño, y
  volumen. Solo aparece lo que sirve para esa entidad, más lo que ya tenga puesto.
- **Reglas:** "reproducir un sonido", con lista, **▶** y volumen. Se lee "reproducir moneda.wav".
- Play suena; Pausa lo calla y sigue donde iba; Paso no suena; Reset, abrir y recargar lo paran.
- El aviso "⚠ Falta assets/…" incluye los sonidos.

### Juego exportado

- El programa usa el mismo `Audio`. El menú de pausa calla el sonido y Empezar de nuevo lo reinicia.
- La exportación copia los sonidos que nombran `music=`, `sound(...)` y `sfx(...)`, y falla si falta
  alguno, como con las imágenes. A los `.wav` les quita todo salvo `fmt `, `fact` y `data`: hay
  programas que guardan ahí la ruta del original. Los comentarios de un `.ogg` (título, autor) se
  quedan: suelen ser el crédito que pide su licencia.

### Ejemplo

`examples/sonido/`: un nivel 2D con música, salto, caída, daño y monedas, y un segundo con la misma
música, para oír que no se corta. Los `.wav` los crea un script del repositorio: son nuestros.

## Aceptación

- Round-trip y parches de `music`, `sound(...)` y `sfx(...)`; errores claros y mundo intacto; las copias
  conservan sus diferencias de `sfx` al reemplazar el elemento.
- Los eventos `Sound` salen en el paso correcto y dos partidas iguales dan los mismos.
- `list_assets` muestra `salto.wav sound 0.4s`.
- `motor-audio` probado con muestras: música en bucle, volumen, pausa, archivo roto, archivo que falta.
- `cargo tree` no muestra `symphonia`, ni `alsa-sys` en Linux.
- Studio: elegir, escuchar y deshacer. Todos los textos, en inglés y en español.
- Un juego exportado lleva sus sonidos y su programa los reproduce.
- fmt, clippy y tests pasan en los tres sistemas.

## Queda para una persona

- **Oír el resultado en Windows y macOS**: CI compila y prueba la mezcla, pero no tiene altavoces.

## Límites conocidos

- En Linux hace falta PulseAudio o PipeWire, lo normal en un escritorio. Solo con ALSA, silencio.
- En Windows y macOS, si se desconecta el altavoz en uso, no se oye nada hasta volver a abrir el juego.
