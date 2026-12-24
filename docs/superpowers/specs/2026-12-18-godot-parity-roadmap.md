# Orbit Engine: hoja de ruta de funcionalidades para competir con Godot

Fecha: 2026-12-18 · Estado: encargo para el agente implementador · Base: `main` (v0.1)

Este documento es el **encargo** de las funcionalidades que le faltan a Orbit Engine para ser
un motor competente al lado de Godot. Está pensado para el agente que las va a construir. Cada
funcionalidad tiene un objetivo, una propuesta de cómo encaja en el motor, las reglas que no
puede romper y unos criterios de aceptación.

**Las sintaxis DSL de este documento son propuestas.** El agente puede ajustarlas en el diseño
de cada funcionalidad. Lo que no puede cambiar son las reglas de la sección 1: lo que haga
tiene que funcionar *como el resto del motor*, no como un añadido aparte.

---

## 0. Por qué y qué es el éxito

Orbit Engine compite con Godot desde otro sitio: lo usan **agentes de IA** (DSL compacto,
parches atómicos, simulación determinista y servidor MCP) y **personas que no programan**
(Orbit Engine Studio, en español). No hay que copiar Godot pieza a pieza. Hay que cubrir lo
que un juego necesita para **hacerse, probarse y publicarse**, manteniendo esas dos ventajas.

**Éxito:**

- Una persona sin programar, ayudada por el asistente de Studio, hace un juego 3D o 2D
  completo con menús, niveles, sonido, diálogos, enemigos y guardado, y lo exporta a un
  ejecutable que funciona en el ordenador de otra persona.
- Un agente de IA hace lo mismo solo por MCP, con el DSL y `simulate`, sin capturas de
  pantalla salvo para revisar el aspecto.

**Fracaso aunque "funcione"** (anti-objetivos):

- Que una funcionalidad no pueda escribirse en el DSL, y por eso no pueda guardarse en la
  escena, deshacerse en Studio ni usarse por MCP.
- Que el DSL deje de ser compacto: una escena típica no debe crecer en tokens por tener
  funcionalidades que no usa.
- Que la simulación deje de ser determinista: la misma escena con la misma entrada scriptada
  debe dar siempre el mismo resultado, en Linux, Windows y macOS.
- Que algo dependa de herramientas instaladas en la máquina de desarrollo (Rust, Python,
  Blender, cuentas). Orbit Engine es un producto comercial y tiene que funcionar en la
  máquina del cliente tal como se instala.
- Que la interfaz de Studio hable en jerga de programador.

---

## 1. Reglas comunes (obligatorias para todas las funcionalidades)

Salen de `CLAUDE.md`, `docs/dsl-spec.md` y de cómo está construido el motor hoy. Léelos antes
de empezar.

### 1.1 Todo es DSL

- Cada funcionalidad nueva que forme parte de un juego (sonido, luz, cámara, interfaz,
  reglas, animaciones…) **se escribe en el DSL**, línea a línea, sin comillas, llaves ni JSON.
- **Parser, serializador, parches y documentación van juntos.** Al cambiar la gramática se
  actualizan a la vez:
  `motor-core/src/dsl.rs`, `motor-core/src/patch.rs`, `docs/dsl-spec.md`, la descripción de
  `apply_patch` en `motor-cli/src/mcp.rs` y las herramientas de `motor-tools`, más los tests.
- **El serializador es canónico**: `parse_dsl(serialize_dsl(w)) == w` para cualquier escena.
  Los valores por defecto no se escriben.
- **Orden canónico del archivo.** Hoy es `scene`, `def`, `e`, `on`. Cada tipo de línea nueva
  tiene un sitio fijo en ese orden, documentado en `dsl-spec.md`.
- **Parches atómicos**: si una línea falla, el mundo queda intacto y el error nombra la línea.
  Cada línea nueva tiene su forma de añadir, cambiar y borrar con parches.
- **Elementos y copias** (`def` / `e :elemento`): si un atributo nuevo pertenece al aspecto o
  al comportamiento, puede ir en un `def`. Las copias guardan solo sus diferencias
  (`override_tokens`). Al reemplazar un `def`, cada copia conserva sus diferencias. Lo que es
  de cada copia (posición, rotación, patrulla, padre…) no puede ir en un `def`.
- **Texto libre** (diálogos, interfaz): como no hay comillas, el texto va hasta el final de la
  línea. Debe aceptar UTF-8 completo (tildes, ñ, ¿¡). El serializador lo escribe tal cual.

### 1.2 Simulación determinista

- Paso fijo de 1/60 s (`sim::step`). La entrada scriptada (`simulate`, `motor-cli run
  --inputs`) se reproduce exactamente.
- Nada de `HashMap` con orden de iteración variable, reloj del sistema ni aleatoriedad sin
  semilla dentro de la simulación. Si hace falta azar, se usa un generador con semilla
  derivada de la escena, del tick y del id de la entidad.
- **Lo que no afecta al juego se queda fuera de la simulación**: audio, partículas, post
  procesado y suavizado de cámara son **cosméticos**. La simulación solo emite eventos
  (`SimEvent`), y Studio o el reproductor los convierten en sonido o efectos. Una partida
  sin ventana (`motor-cli run`) debe dar el mismo resultado que en Studio.
- Cada funcionalidad que toca la simulación lleva un test de determinismo: dos ejecuciones
  iguales dan el mismo `World` final.

### 1.3 Capas y crates

| Crate | Qué puede contener |
| --- | --- |
| `motor-core` | Tipos, DSL, parches, simulación, sondas, rutas de archivos. **Sin GPU, sin decodificar imágenes ni audio.** Si necesita un dato de un archivo (por ejemplo, el tamaño de un modelo), lo lee con un analizador mínimo o lo recibe de fuera. |
| `motor-render` | Todo lo de wgpu: mallas, materiales, luces, sombras, partículas, post procesado y capturas PNG. Los tests de GPU van en `crates/motor-render/tests/` e imprimen "Skipping…" si no hay adaptador. Comprueba que se ejecutaron de verdad. |
| `motor-tools` | **Única fuente** de las herramientas de IA (nombres, descripciones, esquemas y lógica). MCP y el asistente las usan. |
| `motor-cli` | `run`, `mcp` y los subcomandos nuevos (`export`, `bench`…). |
| `motor-studio` | El editor. **Nunca modifica el `World` directamente**: construye parches (`patches.rs`) y los aplica con `EditSession::apply` (un paso de deshacer) o `preview` + `commit_preview` (arrastres). Solo el bucle de Play y la recarga desde disco tocan el mundo. |
| Crates nuevos | Cuando haga falta: `motor-audio` (reproducción), `motor-player` (runtime del juego exportado). Nombres `motor-*`. El producto se llama **Orbit Engine** en interfaz, documentación y commits. |

### 1.4 Archivos del proyecto (`assets/`)

- Los archivos viven en `assets/` junto a la escena y se referencian con rutas relativas,
  validadas como hoy (`motor-core/src/assets.rs::validate_asset_path`): sin `/` inicial, sin
  `..`, sin `\`, sin `:`, sin espacios ni paréntesis.
- Al añadir tipos de archivo (`.ogg`, `.wav`, `.glb`, `.ttf`, `.wgsl`…), amplía la
  validación por extensión. Amplía `list_assets` para que liste también esos archivos con un
  dato útil (duración, número de mallas o clips…), y amplía `.gitignore` para que se suban
  los de `assets/`.
- Si falta un archivo o está roto, el juego **sigue funcionando** (forma y color en lugar de
  la imagen, silencio en lugar del sonido). El render y las herramientas lo informan, como
  hoy `; missing assets: …`. La física nunca depende de un archivo de aspecto.

### 1.5 IA (MCP y asistente)

- Cada funcionalidad que añade algo al DSL tiene que verse en las sondas
  (`inspect_world_summary`, `get_entity_state`, `probe_spatial`) de forma compacta. Así el
  agente puede comprobarla sin capturas.
- Las herramientas nuevas van en `motor-tools`. El asistente de Studio solo recibe
  `ToolSet::Assistant`: sin rutas de archivo, sin cargar ni guardar, sin borrar notas. Sus
  cambios pasan por `EditSession::group_apply`.
- Las claves de API solo pasan por `KeyStore`. Los tests nunca usan claves reales ni
  internet: el proveedor se simula con `motor_agent::testing::FakeServer`.
- Cada funcionalidad debe medirse con el banco de tokens (`docs/token-benchmark.md`, carpeta
  `docs/benchmarks/`) si cambia el tamaño de las escenas o de las respuestas de las
  herramientas.

### 1.6 Studio y lenguaje

- La interfaz de Studio, `docs/studio.md` y la pestaña Ayuda van en **español, en tú**
  ("Guarda la escena primero"). README, `dsl-spec.md`, código y comentarios van en inglés.
- Los usuarios no programan: los mensajes dicen qué pasó y qué hacer, sin jerga.
- Cada funcionalidad tiene su forma de usarse desde Studio sin escribir DSL (inspector,
  botón, lista…) y todo se puede deshacer con Ctrl+Z.
- La fuente de egui no tiene todos los símbolos (🧩 y ✕ no se ven; `×` sí). Comprueba que un
  glifo se dibuja antes de usarlo.

### 1.7 Calidad y flujo de trabajo

- **Primero el test** (rojo, luego verde), con código y archivos reales (directorios
  temporales), sin mocks. Los tests de `motor-core` no pueden necesitar GPU ni el crate
  `image`.
- Antes de cada commit tienen que pasar los tres:
  `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`. CI los ejecuta en Linux, Windows y macOS.
- Una rama por funcionalidad (`feature/<nombre>`) desde `develop`, con PR a `develop`.
  Nunca hagas commit directo en `develop`, `stage` ni `main`. Fusionar necesita el visto
  bueno del dueño del repositorio.
- Commits convencionales: `feat(core): …`, `feat(studio): …`, `docs: …`.
- Cada funcionalidad empieza con su diseño en `docs/superpowers/specs/` y su plan en
  `docs/superpowers/plans/`, y termina con un ejemplo en `examples/` que la use.
- Las dependencias nuevas tienen que compilar en los tres sistemas **sin bibliotecas del
  sistema raras**, y su licencia tiene que permitir un producto comercial (MIT, Apache-2.0,
  BSD, zlib).

---

## 2. Lo que ya existe (no rehacer)

- Escenas `mode=2d|3d`, figuras `@box`, `@sphere`, `@rect` y `@circle`, color, rotación.
- Física AABB: `+static`, `+dyn`, `+col`, gravedad, plataformas `+patrol` que llevan encima
  a lo que se apoya en ellas.
- Controlador `+ctrl_basic`: izquierda/derecha, adelante/atrás en 3D, salto.
- Etiquetas `+goal`, `+hazard` y `+<propia>`. Reglas `on goal|hazard|oob -> win|lose|respawn`.
- Sprites PNG con tiras animadas `img(... frames= fps=)`, que se reflejan al mirar a la
  izquierda.
- Elementos reutilizables (`def`) y copias con diferencias.
- Simulación sin ventana con entrada scriptada. Sondas simbólicas. Capturas PNG.
- Studio: pestañas Escena, Elementos, Ideas, Agentes y Ayuda; deshacer; Play / Reset;
  asistente de IA con proveedores Anthropic y OpenAI-compatibles.

---

## 3. Orden de trabajo y dependencias

**Orden decidido por el dueño (2026-12-24): primero, un motor que funciona de principio a fin.**
Este orden manda sobre cualquier otro de este documento:

1. **F1 Exportar.** Se hace a mano, fuera de la automatización. **La automatización no la elige,
   no la planifica ni crea issues de ella**, aunque vea su diseño sin issues cerrados.
2. **F2 Audio**, primera entrega.
3. **F5 Interfaz en el juego**, primera entrega.
4. **F6 Cámaras**, lo que falta: #59, #60 y #61. Ya tienen diseño, plan e issues: no se planifica
   de nuevo ni se crean issues. Primero se corrige #59 (firmas y archivos) para que la cámara vaya
   en el código que comparten Studio y el juego exportado; luego se les devuelve la etiqueta `auto`.
5. El resto de la fase A y las fases B y C, en el orden de la lista. Las segundas entregas de F2 y
   F5 van después de F26.

F3, F4, F7 y F8 están hechas. F2 y F5 tienen una **primera entrega** y una **segunda**, escritas
en su sección. Primero se planifica solo la primera; con sus issues cerrados se pasa al punto
siguiente. La segunda se planifica cuando le toca, al final de la fase A.

F1 saca el bucle de Play de Studio al crate `motor-player`, que comparten Studio y el juego
exportado (issue #91). Todo issue de F2, F5 o F6 que se conecte a Play va al final de su plan, lleva
`Depende de: #91` y se construye sobre ese código, nunca sobre una copia ni solo en Studio.

```text
Fase A (nivel 1) — poder hacer y publicar un juego
  F3 Lógica (hecha) ──> F4 Escenas y niveles (hecha) ──> F8 Guardar/cargar (hecha)
  F7 Entrada configurable (hecha)
  F1 Exportar (a mano, no la coge la automatización)
  F2 Audio, primera entrega (usa las acciones de F3)
  F5 Interfaz en el juego, primera entrega
  F6 Cámaras, lo que falta (#59, #60 y #61)
  F26 Pantalla y opciones del jugador (usa F2, F5 y F7)
  Segundas entregas de F2 y F5
  ★ Demo "La isla del faro" (sección 7), primera versión con sprites

Fase B (nivel 2) — calidad comparable
  F27 Depurar en Play (usa F3; primero, porque ayuda a construir todo lo demás)
  F11 Jerarquía ──> F9 Modelos 3D ──> F10 Animación
  F12 Física completa ──> F16 IA de enemigos y navegación
  F13 Luces y materiales ──> F17 Post procesado
  F14 Partículas · F15 Tilemaps 2D · F28 Fondos 2D con parallax (usa F6)
  ★ Demo "La isla del faro", segunda versión con modelos, luces y partículas

Fase C (nivel 3) — profesional
  F18 Editor de animaciones · F20 Rendimiento · F21 Idiomas · F25 Shaders
  F19 Web y móvil · F22 Multijugador · F23 Extensiones · F24 Terreno, agua y vegetación
```

Dentro de las fases B y C, el orden de la lista es el recomendado.

---

## 4. Nivel 1: imprescindible para hacer un juego publicable

### F1. Exportar el juego

**Objetivo.** Convertir un proyecto en un juego que se abre con doble clic en Windows, macOS y
Linux, sin Studio, sin Rust y sin internet.

**Propuesta.**
- Crate nuevo `motor-player`: el runtime del juego. Ventana winit, render con `motor-render`,
  simulación con `motor-core`, audio (F2), interfaz del juego (F5) y entrada (F7). Sin
  editor, sin asistente, sin MCP.
- Studio y la instalación de Orbit Engine **traen ya compilado** el `motor-player` de cada
  sistema. Exportar no compila nada: copia el reproductor del sistema elegido y le añade un
  paquete con las escenas, `assets/` y el archivo de proyecto (F4). El paquete puede ser un
  archivo junto al ejecutable o uno pegado a su final.
- `motor-cli export <proyecto> --target windows|macos|linux --out <carpeta>`.
- Studio: botón **Exportar juego…** con el nombre del juego, el icono (PNG), el sistema y la
  carpeta de destino. Al terminar dice dónde quedó y cómo probarlo.
- macOS: genera un `.app`. Windows: `.exe` con icono. Linux: ejecutable con su carpeta.
  La firma de código queda fuera; documenta cómo hacerla.

**Reglas.** El juego exportado se comporta exactamente igual que el Play de Studio, con la
misma simulación y los mismos eventos. No incluye claves ni notas del tablero Ideas.

**Aceptación.**
- Test: exportar `examples/minigame.dsl` a una carpeta temporal y comprobar que el paquete
  contiene la escena y sus archivos, y que el reproductor lo carga en modo sin ventana
  (`motor-player --headless --ticks N`) con el mismo resultado que `motor-cli run`.
- CI compila `motor-player` para los tres sistemas.
- Documentado en `docs/studio.md` (en español) y en el README.

---

### F2. Audio

**Objetivo.** Música de fondo, efectos de sonido y sonido 3D según la posición.

**Primera entrega (lo que se planifica ahora).** Música de escena que se repite; efectos desde las
reglas y desde el salto, la caída y el daño; volumen; elegir y escuchar un sonido en Studio;
`.ogg` y `.wav`. Suena igual en el Play de Studio y en el juego exportado.

**Segunda entrega (más tarde).** Sonido 3D según la posición (`at=self` y la atenuación con la
distancia). El menú de opciones con los volúmenes es de F26.

**Propuesta.**
- Formatos `.ogg` y `.wav` en `assets/`.
- Música de escena: `scene isla mode=3d music=tema.ogg vol=0.6`.
- Efectos como acción de reglas (F3): `sound(salto.ogg)`, `sound(golpe.ogg vol=0.8 at=self)`.
  `at=self` lo coloca en la posición de la entidad: en 3D suena desde allí y se atenúa con la
  distancia a quien escucha (la cámara).
- Sonidos automáticos del controlador sin reglas, en el elemento:
  `def heroe … sfx(jump=salto.ogg land=caer.ogg hurt=ay.ogg)`.
- Crate `motor-audio` con una biblioteca pura de Rust (por ejemplo `rodio` o `kira`; evalúa
  la que compile sin dependencias raras en los tres sistemas).
- La simulación emite `SimEvent::Sound { file, at, vol }`. Studio y el reproductor lo
  reproducen. `motor-cli run` y `simulate` lo listan como evento y no suenan.
- Volumen general, de música y de efectos en el reproductor (menú de opciones, F26).

**Reglas.** El audio es cosmético (1.2). Si falta un archivo de sonido, no suena y se informa,
pero el juego no falla. Sin sonido disponible (sin tarjeta de audio, CI), todo sigue
funcionando.

**Aceptación.**
- Tests de core: los eventos `Sound` salen en el tick correcto, de forma determinista.
- `list_assets` muestra los sonidos con su duración (`salto.ogg 0.4s`).
- Studio: en el inspector se elige un sonido de una lista con un botón ▶ para escucharlo.

---

### F3. Lógica de juego: eventos, variables y acciones

**Objetivo.** Que el juego reaccione: sumar puntos, abrir puertas, quitar vida, cambiar de
nivel, hablar con personajes. Es el equivalente a GDScript y señales en Godot, pero
**declarativo** y escrito en el DSL, para que lo entiendan quien no programa y los agentes.

**Propuesta** (amplía `on <event> -> <action>` sin romper lo que ya existe).

```text
var monedas=0
var vida=3 max=3

on touch(:heroe :moneda) -> destroy(other), add(monedas 1), sound(moneda.ogg)
on touch(:heroe :murcielago) -> add(vida -1), hurt(self 1.0)
on var(vida<=0) -> lose
on var(monedas>=5) -> p(puerta -col -vis), say(viejo ¡Abriste la puerta del faro!)
on interact(:heroe viejo) -> talk(viejo intro)
on timer(30) -> spawn(:murcielago at(4,3,0))
on goal -> win
```

- **Eventos:** `touch(A B)` (A toca B; `A` y `B` pueden ser un id, un `:elemento` o una
  `+etiqueta`), `enter(A zona)` y `exit(A zona)` (con F12), `interact(A B)` (pulsar la
  acción "interactuar" cerca de B), `var(<cond>)` (se cumple una condición, flanco de subida),
  `timer(<s>)` y `every(<s>)`, `start`, `dead(A)` (vida a cero), y los actuales `goal`,
  `hazard` y `oob`.
- **Acciones** (varias separadas por coma, en orden): `win`, `lose`, `respawn`, `set(v n)`,
  `add(v n)`, `destroy(x)`, `spawn(:elem at(...))`, `p(<id> …)` (el mismo lenguaje de
  parche aplicado en juego), `sound(...)`, `say(...)` / `talk(...)` (F5), `goto(escena)`
  (F4), `save` / `load` (F8), `hurt(x seg)` (invulnerable `seg` segundos).
- `self` y `other` se refieren a las dos entidades del evento.
- **Vida:** `+hp(3)` en un elemento o entidad. Recibir daño de un `+hazard` resta 1 y da
  invulnerabilidad un momento. Al llegar a 0 dispara `dead(...)`.
- Varias reglas por evento: la regla actual "una por evento" se mantiene para las formas
  antiguas (`on goal -> win`), y las nuevas formas con argumentos se acumulan en orden de
  archivo. Define en el diseño cómo se borran y se reemplazan con parches (por ejemplo, con
  un nombre: `on@abrir var(monedas>=5) -> …`).

**Reglas.**
- Las variables y la vida son parte del `World` y del DSL, y son deterministas.
- Las acciones `p(...)` ejecutadas en Play cambian el mundo de juego, no la escena guardada.
  Reset vuelve a la escena de antes de Play, como hoy.
- El orden de evaluación es fijo (orden del archivo, y dentro de un tick un orden fijo de
  entidades) y está documentado.
- Una acción que falla en Play (por ejemplo, destruir algo que ya no existe) no rompe el
  juego: se ignora y aparece en los eventos.

**Aceptación.**
- Tests de core por evento y por acción. Test de determinismo de una escena con reglas
  encadenadas. Round-trip de todas las formas nuevas.
- Sonda: `inspect_world_summary` muestra variables y vida (`vars monedas=2 vida=3`).
- Studio: pestaña o panel **Reglas** con frases en lugar de código ("Cuando el **héroe**
  toque una **moneda** → **borrar** la moneda, **sumar 1** a monedas"), hecho con listas
  desplegables. Cada cambio es un parche que se puede deshacer.
- El asistente sabe crear reglas: actualiza las descripciones de las herramientas.

---

### F4. Varias escenas, niveles y proyecto

**Objetivo.** Menú principal, varios niveles, pantalla de fin de partida, y pasar de una a
otra conservando lo que haga falta (puntos, vida).

**Propuesta.**
- Archivo de proyecto `proyecto.orbit` (o `game.dsl`) en la raíz, en el mismo estilo de
  líneas:
  ```text
  game La_isla_del_faro start=menu.dsl icon=assets/icono.png
  keep monedas vida
  ```
- Acción `goto(nivel2.dsl)` y, opcionalmente, punto de entrada `goto(nivel2.dsl at=puerta)`.
- `keep` indica qué variables pasan de una escena a otra.
- Studio: abre el **proyecto**, con una lista de escenas para abrir, crear y marcar como la
  de inicio. Play arranca la escena actual. **Probar juego** arranca desde la escena de
  inicio.
- MCP: `load_scene` acepta escenas del proyecto. Una herramienta `project_info` lista
  escenas y variables que se conservan.

**Reglas.** Cada escena sigue siendo un `.dsl` independiente, que se puede abrir y probar
sola. Los `def` se pueden compartir entre escenas con `use elementos.dsl` (un archivo solo de
`def`). Así Studio deja de tener un catálogo por escena (era un no-objetivo del proyecto de
Elementos, ahora pasa a objetivo).

**Aceptación.** Test: una partida scriptada pasa por tres escenas y conserva las variables de
`keep`. `simulate` informa del cambio de escena en los eventos.

---

### F5. Interfaz dentro del juego (HUD, menús y diálogos)

**Objetivo.** Texto en pantalla, contadores, barras de vida, botones, menús y cuadros de
diálogo con varias líneas y opciones.

**Primera entrega (lo que se planifica ahora).** Texto con variables, contadores y barras; botones
que ejecutan acciones; pantallas de inicio, pausa y fin con unos valores por defecto que ya sirven.
Todo se edita en Studio sin escribir DSL y se usa con teclado, ratón y mando. Funciona igual en el
Play de Studio y en el juego exportado.

**Segunda entrega (más tarde).** Diálogos con opciones (`dlg`, `talk`, `say`) y su editor; elementos
`image` y `panel`, `icon(...)` y fuente propia (`font=`).

**Propuesta (de las dos entregas).**
```text
ui vida_txt top-left text(Vida: {vida}/{vida.max})
ui monedas top-right text({monedas} monedas) icon(moneda.png)
ui barra top-left bar(vida) at(0,24) w=120 col(#e63946)
ui jugar center button(Jugar) -> goto(nivel1.dsl)
ui salir center button(Salir) at(0,48) -> quit

dlg viejo intro
| ¡Hola, viajero! El faro lleva años apagado.
| Trae 5 monedas y te abriré la puerta.
? Vale -> set(mision 1)
? Ahora no
```
- `ui`: anclaje (`top-left`, `center`…), tipo (`text`, `bar`, `image`, `button`, `panel`),
  desplazamiento en píxeles, colores. `{var}` muestra el valor de una variable.
- `dlg <hablante> <id>` seguido de líneas `|` (texto) y `?` (opciones con acción). Lo abre
  la acción `talk(...)`. `say(<hablante> texto)` muestra una línea suelta. Durante un
  diálogo, el jugador no se mueve. Avanza con la acción "interactuar".
- Pantallas de pausa y de fin de partida configurables con `ui`, y unas por defecto si no
  hay ninguna.
- Fuente: la de egui por defecto, o `font=assets/letra.ttf` en `game`.
- Implementación: egui sirve para dibujar la interfaz del juego tanto en Studio (dentro de la
  vista Play) como en `motor-player`. El estado de los diálogos (línea actual, opción
  elegida) es parte de la simulación y es determinista. El dibujo no lo es.

**Reglas.** Los textos aceptan tildes, ñ y ¿¡ y se comprueba que se dibujan. La entrada
scriptada necesita poder elegir opciones (`0-10:interact`, `down`, `up`).

**Aceptación.**
- Tests de core: un diálogo avanza y su opción ejecuta la acción. Round-trip de `ui` y `dlg`.
- Captura PNG con la interfaz incluida, en un test de render.
- Studio: editor de diálogos en una pestaña (lista de líneas y opciones, sin escribir DSL).
  Edición de `ui` arrastrando sobre una vista previa de la pantalla.
- Sonda: `inspect_world_summary` lista los elementos de interfaz y los diálogos de forma
  breve, y en Play dice qué diálogo está abierto.

---

### F6. Cámaras

**Objetivo.** Cámara que sigue al jugador en 2D y en 3D, con suavizado, límites, varias
cámaras y cambios de cámara por reglas.

**Propuesta.**
```text
cam main follow=jugador dist=8 height=4 pitch=-20 smooth=0.15
cam main2d follow=jugador bounds(-20,-5..40,15) deadzone(2,1)
cam faro at(10,6,-4) look=faro
on enter(:heroe zona_faro) -> camera(faro 2.0)
```
- Modos: fija (`at`/`look`), seguimiento en tercera persona (3D), seguimiento lateral (2D),
  y órbita con el ratón opcional en Play (`orbit=mouse`).
- `camera(<id> [transición])` cambia de cámara.
- Movimiento relativo a la cámara en 3D (`ctrl_basic` relativo): define en el diseño si la
  orientación de la cámara entra en la simulación. Si entra, tiene que ser determinista y
  aparecer en la entrada scriptada.
- Temblor de cámara (`shake(0.3)`) como acción cosmética.

**Reglas.** La cámara del editor (orbitar y hacer zoom en Studio) sigue siendo la de editar.
La cámara del juego solo manda en Play y en el reproductor. La captura de `capture_frame`
acepta `camera=<id>`.

**Aceptación.** Tests de la posición de cámara calculada a partir de un `World` (sin GPU).
Studio: inspector de cámara y botón "Ver desde esta cámara".

---

### F7. Entrada configurable

**Objetivo.** Acciones con nombre asignables a teclas, mando y ratón, en lugar de las cinco
fijas de hoy (`left`, `right`, `fwd`, `back`, `jump`).

**Propuesta.**
```text
input jump=Space,PadA
input attack=J,MouseLeft,PadX
input interact=E,PadY
input pause=Escape,PadStart
```
- Acciones por defecto (`left right fwd back jump attack interact pause`) con teclas por
  defecto, así una escena sin líneas `input` funciona igual que hoy.
- Acciones propias que se usan en reglas: `on press(dash) -> …`.
- Mando con `gilrs` (o similar). Ratón: botones y posición, y su rayo sobre la escena (F12).
- `InputState` pasa a un conjunto de acciones con orden estable. La entrada scriptada
  acepta cualquier acción por nombre (`0-10:attack`).
- El reproductor tiene una pantalla para cambiar las teclas, que se guarda en la
  configuración del jugador (no en la escena).

**Aceptación.** Las escenas y los scripts de entrada actuales siguen funcionando sin cambios
(test de compatibilidad). Tests de acciones propias en reglas.

---

### F8. Guardar y cargar partida

**Objetivo.** Continuar donde se dejó: escena actual, variables, vida, posiciones y lo que
se destruyó.

**Propuesta.**
- Acciones `save([ranura])` y `load([ranura])`. Los menús de F5 las usan. Opción
  `autosave` en `game`.
- Se guarda en la carpeta de datos del usuario de cada sistema (con `directories` o
  similar), **nunca** junto a la escena ni dentro del paquete exportado.
- Formato: texto en el estilo del DSL (preferido, para que lo lean los agentes) o JSON con
  `serde`. Incluye la versión del formato.
- Qué se guarda: escena, variables, y el estado de juego de las entidades que cambió
  respecto a la escena (posición, vida, destruidas). No se guarda la escena entera.

**Aceptación.** Test: jugar N ticks, guardar, seguir, cargar, y el mundo queda igual que en
el momento de guardar. Test de un archivo de guardado de una versión antigua o roto: el
juego no falla y avisa.

---

### F26. Pantalla, resolución y opciones del jugador

**Objetivo.** Que el juego exportado se vea bien en cualquier monitor (en ventana o a pantalla
completa, de 720p a 4K, en 16:9, 16:10 o ultrapanorámico) y que el jugador tenga el menú de
opciones que espera de un juego publicado (pantalla, volumen, teclas, idioma), guardado entre
partidas. En Godot son los ajustes de ventana y los modos de estirado (`stretch mode` /
`aspect`) del proyecto. Hoy la hoja de ruta reparte trozos del menú de opciones (volumen en
F2, teclas en F7) pero no cubre la pantalla.

**Propuesta.**
- Atributos nuevos en la línea `game` de `proyecto.orbit` (F4):
  ```text
  game La_isla_del_faro start=menu size=1280x720 stretch=keep fullscreen
  ```
  - `size=<ancho>x<alto>`: resolución de diseño. La interfaz (F5) se coloca y se escala
    respecto a ella, así que un botón queda en el mismo sitio en cualquier monitor.
  - `stretch=expand|keep|pixel`: `expand` (por defecto) enseña más escenario en pantallas
    más anchas; `keep` mantiene la proporción con bandas negras; `pixel` escala solo por
    números enteros, para pixel art nítido.
  - `fullscreen`: arranca a pantalla completa. En el reproductor, Alt+Intro y F11 alternan.
- Menú de opciones por defecto en `motor-player` y en **Probar juego**, dibujado con F5:
  pantalla completa, sincronización vertical, tamaño de la interfaz, volúmenes (F2), teclas
  (F7) e idioma (F21 cuando exista). Se abre con la acción `options` (desde un `ui … button`
  o desde la pausa). Quien quiera uno propio lo hace con `ui` y la misma acción.
- Ajustes del jugador en un archivo de texto, en el estilo de líneas del DSL y con versión,
  en la carpeta de datos del usuario (la misma que F8). Nunca en la escena ni en el paquete
  exportado.

**Reglas.**
- Cosmético (1.2): resolución, modo de ventana y escala no entran en la simulación. Con
  `stretch=expand` cambia lo que se ve, nunca lo que pasa: `motor-cli run` da el mismo
  resultado.
- Los clics y la posición del ratón (F7, F12) se convierten de píxeles de pantalla a la
  resolución de diseño, así una interfaz funciona igual en 4K que en 720p.
- Sin estos atributos, todo se comporta como hoy. Los valores por defecto no se escriben.
- Si el archivo de ajustes falta, es antiguo o está roto, se usan los valores por defecto y se
  avisa; el juego no falla.

**Aceptación.**
- Tests sin GPU de la función que calcula el rectángulo de dibujo y la escala para cada
  `stretch` en varias ventanas (1920×1080, 2560×1080, 1366×768, 800×600 partiendo de
  1280×720), y de la conversión de coordenadas de un clic.
- Round-trip de los atributos nuevos de `game` y del archivo de ajustes; test de un archivo de
  ajustes roto.
- Test de render: con `stretch=pixel` a escala 2, cada píxel de diseño ocupa 2×2 píxeles
  iguales (sin borrosidad).
- Studio: en los ajustes del proyecto, una lista "Cómo se adapta a la pantalla" con frases
  ("Enseñar más escenario", "Mantener la forma con bandas negras", "Pixel art nítido") y una
  vista previa con varios tamaños de pantalla. `project_info` muestra
  `size=1280x720 stretch=keep`.

---

## 5. Nivel 2: para competir en calidad

### F9. Modelos 3D (glTF/GLB)

**Objetivo.** Usar modelos 3D reales con sus materiales y texturas.

**Propuesta.**
- `mdl(casa.glb)` como **aspecto**, igual que `img(...)`: la figura (`@box`, `@sphere`…)
  sigue siendo el cuerpo físico, y el modelo se dibuja encima, escalado para llenarla
  (`fit=contain|stretch`) o a su tamaño (`fit=none`). La física nunca depende del modelo.
- Studio puede **proponer** la caja de colisión a partir del tamaño del modelo al
  asignarlo, como un parche que se puede deshacer.
- Crate `gltf` en `motor-render`. Si `motor-core` necesita el tamaño del modelo, lo lee del
  `min`/`max` de los accesores sin decodificar texturas, o lo recibe de Studio.
- Materiales PBR del glTF (color base, metálico, rugosidad, normal, emisivo) cuando exista
  F13. Hasta entonces, solo color base y textura.
- `list_assets` muestra `casa.glb 3 mallas, 2 clips, 1.2×2.0×1.0`.

**Aceptación.** Test de render con un `.glb` pequeño en `examples/`, con licencia libre
(hecho por nosotros). Si el archivo falta, se dibuja la figura y se informa.

---

### F10. Animación

**Objetivo.** Personajes que caminan, saltan y atacan con animaciones distintas, y objetos
que se mueven o cambian de color con el tiempo.

**Propuesta.**
- **Estados automáticos** que salen de la simulación, sin programar: `idle`, `run`, `jump`,
  `fall`, `hurt`, `attack`, `dead`. Cada estado elige una tira de imágenes o un clip del
  modelo:
  ```text
  def heroe @box(0.8,1.8,0.8) mdl(heroe.glb) anim(idle=Idle run=Run jump=Jump hurt=Hit)
  def heroe2d @rect(1,1) img(heroe_idle.png frames=4) anim(run=heroe_run.png:6 jump=heroe_jump.png:2)
  ```
- Animación de esqueleto de glTF en `motor-render` (skinning en la GPU) con mezcla corta
  entre clips.
- **Interpolaciones simples** de propiedades: `+spin(0,90,0)`, `+bob(0.2 1.5)` (amplitud y
  frecuencia), `+tween(col #ff0000..#ffffff 0.5 loop)`, `+tween(scale 1..1.2 0.3 pingpong)`.
- Eventos de animación opcionales: `on anim_end(:heroe attack) -> …`.

**Reglas.** El estado de animación (qué clip y en qué momento) es determinista y sale del
tick. Las interpolaciones que mueven cosas con colisión afectan a la física y son
deterministas. Las que solo cambian el aspecto pueden ser cosméticas.

**Aceptación.** Tests de core de la máquina de estados (de una entrada scriptada sale la
secuencia de estados esperada). Test de render de un modelo con esqueleto en dos tiempos
distintos. Studio: en Elementos, una lista "Animaciones" con vista previa de cada estado.

---

### F11. Jerarquía de objetos (padre e hijos)

**Objetivo.** Objetos dentro de otros: un arma en la mano, una puerta en su marco, un
personaje hecho con varias piezas, un grupo que se mueve entero.

**Propuesta.**
- `e espada :arma in(jugador) at(0.6,0.2,0)`: `at` pasa a ser relativo al padre.
- Los hijos heredan posición, rotación y escala, y se mueven con el padre (también en
  `+patrol`). Destruir al padre destruye a los hijos.
- Un `def` puede incluir hijos (un "prefabricado"):
  ```text
  def farola @box(0.2,3,0.2) col(#333333)
  + luz @sphere(0.3) at(0,1.6,0) col(#ffd166) +light(point 4)
  ```
  Define en el diseño cómo guardan sus diferencias las copias de hijos.
- Studio: árbol en el panel de escena y arrastrar para cambiar de padre (como parche).

**Reglas.** Orden de serialización estable (el padre antes que los hijos). Iteración de la
simulación en un orden fijo. `probe_spatial` muestra la posición en el mundo.

**Aceptación.** Tests de transformaciones encadenadas, del round-trip y de que un parche
`p jugador at(...)` mueve también a los hijos.

---

### F12. Física completa

**Objetivo.** Física a la altura de un juego 3D moderno.

**Propuesta.**
- Formas de colisión: caja orientada (rotada de verdad), esfera, **cápsula** (personajes),
  malla convexa y malla estática del modelo (`+col(mesh)`) para escenarios.
- **Zonas** (`+area`): detectan sin chocar y disparan `enter` y `exit` (F3).
- **Capas**: `layer=enemigos mask=mundo,jugador`.
- Cuerpos cinemáticos (`+kin`), rampas y escalones para el controlador (`slope=45 step=0.3`),
  fricción y rebote (`bounce=0.5 friction=0.8`), masa, impulsos como acción (`push(x 0,8,0)`).
- Consultas: rayos y formas. Herramienta MCP `raycast(from dir)` que responde de forma
  compacta.
- Evalúa `rapier2d` / `rapier3d` con la opción de determinismo entre plataformas
  (`enhanced-determinism`) frente a ampliar el motor AABB actual. El criterio es que siga
  siendo determinista en los tres sistemas (test en CI comparando el resultado).

**Reglas.** Las escenas de hoy (AABB, plataformas que llevan cosas encima, `+goal` y
`+hazard`) dan el mismo resultado o uno muy parecido, documentado. Los tests de
`sim.rs` actuales siguen pasando o se justifican en el PR.

**Aceptación.** Tests de cada forma, de las zonas, de las capas y de las rampas. Test de
determinismo entre plataformas en CI (huella del `World` final igual en Linux, Windows y
macOS).

---

### F13. Luces y materiales

**Objetivo.** Que una escena 3D se vea profesional, no con la luz fija del shader actual
(`shader.wgsl`, luz principal + relleno + ambiente fijos).

**Propuesta.**
```text
scene isla mode=3d bg=#87ceeb sky=gradient(#87ceeb,#f4e1c1) fog(#bcd4e6 20..80) ambient=0.3
light sol sun dir(-0.4,-1,-0.3) col(#fff2d9) power=1.2 shadows
light farol point at(4,3,0) col(#ffd166) range=6
light foco spot at(0,5,0) dir(0,-1,0) angle=30
def roca @box(1,1,1) mat(rough=0.9 metal=0 emit=#000000)
```
- Luces: sol, puntuales y focos, con un número máximo documentado.
- Sombras del sol (shadow map en cascada o simple). Sombras de puntuales opcionales.
- Material PBR: `mat(...)` en entidades y elementos, y los del glTF (F9).
- Cielo con degradado o imagen, y niebla.
- 2D: luces 2D opcionales, o sin cambios.

**Reglas.** Sin luces en la escena, el aspecto es el de hoy (compatibilidad). Sprites sin
iluminación por defecto, como hoy.

**Aceptación.** Tests de render por tipo de luz y con sombras (comparación de píxeles con
tolerancia). Studio: las luces se ven como iconos en el editor y se mueven arrastrando.

---

### F14. Partículas

**Objetivo.** Humo, chispas, polvo al aterrizar, explosiones, lluvia.

**Propuesta.**
```text
fx polvo img(polvo.png) n=12 life=0.6 speed=1..2 spread=60 gravity=-2 size=0.3..0.1 fade
def heroe … fx(land=polvo)
on dead(:murcielago) -> fx(explosion at=self)
e lluvia fx(lluvia loop) at(0,10,0) area(20,0,20)
```
- Simulación de partículas en `motor-render` (o en la GPU), **cosmética**: no afecta al
  juego. Usa una semilla fija para que las capturas se puedan comparar.

**Aceptación.** Test de render de un emisor en un tick fijo (determinista con semilla).
Round-trip de `fx`. Studio: editor de efectos con vista previa en vivo.

---

### F15. Tilemaps 2D

**Objetivo.** Pintar niveles 2D con baldosas, con colisión automática.

**Propuesta.**
```text
tileset suelo img(tiles.png tile=16) solid=1,2,3 hazard=9
tiles nivel suelo at(-10,-5) cell=1
| ........................
| ......22........333.....
| 111111111111..1111111111
```
- Cada carácter es una baldosa (tabla de caracteres en `tileset`). Compacto para los
  agentes, legible en git.
- La colisión se genera uniendo baldosas sólidas en rectángulos grandes (pocos cuerpos).
- Studio: pincel, goma y relleno sobre la vista 2D, y cada trazo es un parche.
- Autotiling (bordes automáticos) opcional en una segunda iteración.

**Aceptación.** Tests de la fusión de colisiones y del round-trip. Un parche que cambia una
fila es una sola línea.

---

### F16. IA de enemigos y navegación

**Objetivo.** Enemigos que persiguen, huyen, patrullan por rutas y encuentran el camino.

**Propuesta.**
```text
def slime … +chase(:heroe r=6 v=2.5) +hp(2) +stompable
def guardia … +path(p1 p2 p3 v=2 loop) +see(:heroe r=8 fov=90) 
on see(guardia :heroe) -> p(self +chase(:heroe r=12 v=4))
```
- Comportamientos: `+chase`, `+flee`, `+path` (puntos con nombre o coordenadas),
  `+wander(r)` (con semilla), `+see` (visión con rayos de F12).
- `+stompable`: saltar encima lo daña. Ataque del jugador con la acción `attack` y un área
  delante (`+melee(range=1 dmg=1)`).
- Navegación: A* sobre una rejilla generada a partir de los cuerpos estáticos (2D y 3D en
  el plano). Navmesh 3D en una segunda iteración.
- Opcional, más adelante: árboles de comportamiento declarativos en el DSL.

**Reglas.** Todo es determinista. Ante empates, A* desempata por un orden fijo.

**Aceptación.** Tests de cada comportamiento con entrada scriptada. Test de A* rodeando un
muro. Sonda: `get_entity_state` dice qué está haciendo el enemigo
(`state=chase target=jugador`).

---

### F17. Post procesado

**Objetivo.** Acabado visual: brillo, corrección de color, viñeta, contornos.

**Propuesta.** `scene … post(bloom=0.6 vignette=0.3 tonemap=aces exposure=1.1 lut=calido.png)`.
Cadena de pasadas en `motor-render` sobre un render en HDR. Cosmético.

**Aceptación.** Tests de render con cada efecto. Sin `post`, la imagen es la de hoy.

---

### F27. Depurar en Play: pausa, paso a paso, rebobinar y "¿por qué no pasó?"

**Objetivo.** Cuando algo no funciona ("la puerta no se abre"), que quien no programa y el
agente vean qué pasó sin adivinar: pausar, avanzar tick a tick, volver atrás y ver qué reglas
se dispararon y cuáles no. Es el equivalente al depurador de Godot (pausa, árbol remoto,
monitores), pero aprovechando la ventaja de Orbit Engine: como la simulación es
determinista, cualquier momento de la partida se puede reproducir exactamente.

**Propuesta.**
- Studio, en Play: **Pausa**, **Avanzar un paso** (1 tick) y una barra de tiempo para
  **rebobinar**. Rebobinar re-simula desde la escena de antes de Play con la entrada grabada,
  usando instantáneas cada N ticks para ir rápido. El historial vive en Studio, no en el
  `World`.
- **Registro de la partida** en frases ("3,2 s: el héroe tocó moneda_2 → borrar, sumar 1 a
  monedas"), con las acciones que fallaron (F3). Un clic en una línea salta a ese momento.
- **"¿Por qué no?"**: al elegir una regla, Studio dice si su evento ocurrió alguna vez y, en
  las de `var(...)`, hasta dónde llegó la variable ("monedas llegó a 4 de 5").
- Panel con las variables y la vida en vivo.
- **Guardar esta partida como prueba**: convierte la entrada jugada a mano en un guion de
  `--inputs` (con rangos, compacto). Así un fallo encontrado jugando se puede reproducir con
  `motor-cli run` y pasárselo al agente.
- MCP: `simulate` acepta `trace=rules` y responde con un resumen compacto por regla
  (`abrir: never (monedas max=4)`, `r3 touch(:heroe :moneda): 4× t=1.2,2.0,3.1,4.4`). Su
  coste se mide con el banco de tokens.

**Reglas.** El depurador solo mira: no cambia el mundo ni la escena. El rastro sale de los
`SimEvent` y de leer el `World`; activarlo no puede cambiar el resultado de la partida.
Rebobinar da exactamente el mismo mundo que había en ese tick.

**Aceptación.**
- Test de core: rebobinar al tick N re-simulando da el mismo `World` que se tenía en el tick N
  durante la partida.
- Test: grabar la entrada de una partida tick a tick, convertirla a guion y ejecutarla con
  `motor-cli run` da el mismo resultado.
- Test de `simulate trace=rules` con una regla que nunca se cumple (informa del máximo de la
  variable) y otra que se cumple varias veces.
- Studio: pausa, paso y rebobinar en la vista Play; registro y "¿Por qué no?" en español sin
  jerga.

---

### F28. Fondos 2D con parallax

**Objetivo.** Fondos en capas (cielo, montañas, nubes) que se mueven más despacio que el
primer plano y se repiten sin fin, lo normal en un juego 2D publicado. En Godot es
`Parallax2D`. Hoy un fondo 2D solo puede ser una entidad grande y quieta.

**Propuesta.**
```text
bg cielo img(cielo.png) parallax=0
bg montes img(montes.png) parallax=0.3 repeat=x at(0,2) h=8
bg nubes img(nubes.png) parallax=0.5 repeat=x scroll(-0.4,0)
```
- Línea nueva `bg <id>`, solo en `mode=2d`, con sitio fijo en el orden canónico justo después
  de `scene`. Se dibujan en orden de archivo (la primera, más al fondo) y siempre detrás de
  las entidades.
- `parallax=` de 0 (quieta en pantalla) a 1 (se mueve con el mundo); `repeat=x|y|xy`;
  `at(x,y)` desplazamiento; `h=` alto en unidades del mundo (el ancho sale de la proporción
  de la imagen); `scroll(vx,vy)` movimiento automático en unidades por segundo.
- Se añade, cambia y borra con parches por su id, como las demás líneas.
- En `mode=3d` es un error que remite al cielo de F13.

**Reglas.** Cosmético: sin colisión y fuera de la simulación. La posición de cada capa se
calcula a partir de la cámara del juego (F6) y del tick (no del reloj), así las capturas se
pueden comparar. Si falta la imagen, la capa no se dibuja y se informa en `; missing assets`.
Sin líneas `bg`, el dibujo es el de hoy.

**Aceptación.**
- Round-trip y parches de `bg`.
- Test sin GPU de la función que da el desplazamiento de una capa a partir de la posición de
  la cámara (factor de parallax y vuelta al repetir).
- Test de render: dos capturas con la cámara movida muestran la capa desplazada según su
  factor.
- Studio: lista "Fondo" en la pestaña Escena, con selector de imagen, un deslizador
  "Profundidad" (cerca / lejos) y vista previa moviendo la cámara. `inspect_world_summary`
  lo resume en una línea (`bg cielo,montes,nubes`).

---

## 6. Nivel 3: profesional

Cada punto necesita su propio diseño antes de empezar. Aquí van el objetivo y las reglas que
más importan.

### F18. Editor de animaciones con línea de tiempo
Pestaña en Studio para crear interpolaciones (F10) y cinemáticas: pistas por propiedad,
fotogramas clave, curvas de suavizado y vista previa. Lo que se guarda es DSL
(`anim <nombre>` con líneas de fotogramas clave), y se dispara con `play(<nombre>)` desde
reglas. Todo se puede deshacer.

### F19. Más plataformas: web, Android e iOS
`motor-player` para web (wgpu con WebGPU/WebGL2), Android e iOS. Controles táctiles como
acciones de F7. Exportación desde Studio (F1). La simulación tiene que dar el mismo
resultado que en escritorio (test con una partida scriptada).

### F20. Rendimiento y herramientas de medida
- Dibujo por instancias (hoy hay una uniforme por entidad), recorte de lo que la cámara no
  ve, niveles de detalle para modelos, y reutilización de objetos para `spawn` / `destroy`.
- Contador de FPS y perfilador en Studio (tiempo de simulación, render y audio).
- `motor-cli bench <escena>` con un informe compacto para agentes.
- Objetivo de referencia que hay que documentar, por ejemplo 5.000 entidades a 60 FPS en
  un portátil medio.

### F21. Idiomas (localización)
Tablas de textos `txt <clave> es=… en=…` (o un archivo por idioma) y uso `@clave` en `ui` y
`dlg`. Idioma elegible en el reproductor. Studio muestra los textos sin traducir.

### F22. Multijugador en red
Aprovecha que la simulación es determinista: modelo **lockstep** con entrada compartida (y
rollback opcional) para 2 a 4 jugadores. Varios `+ctrl_basic` con `player=1..4`. Empezar por
multijugador local (varios mandos) antes que en red.

### F23. Extensiones
Sistema de plugins seguro (por ejemplo WebAssembly con permisos limitados) que pueda añadir
componentes, acciones de reglas y herramientas de IA. Las extensiones no rompen el
determinismo ni el DSL canónico: cada extensión declara su gramática y su serialización.
Biblioteca de recursos (elementos, sonidos, modelos) para importar a `assets/`.

### F24. Terreno 3D, agua y vegetación
Terreno por mapa de alturas (`terrain img(alturas.png) size(100,20,100)`) con pintura de
texturas y colisión. Agua con su superficie y su zona (`+area` de nadar). Vegetación
dibujada por instancias. Herramientas de pincel en Studio.

### F25. Shaders personalizados
`mat(shader=agua.wgsl)` con parámetros (`time`, color, texturas). El shader se valida con
`naga` al cargarlo, y si falla se usa el material normal y se informa del error en español
sencillo. Biblioteca de shaders de ejemplo (agua, toon, holograma, disolución).

---

## 7. Demo de validación: "La isla del faro"

Cada fase termina actualizando esta demo en `examples/isla-del-faro/`. Es la prueba de que
las funcionalidades trabajan juntas y es el escaparate del motor (Studio y vídeo de
presentación). Todo el arte (PNG, GLB, OGG) es original y hecho para el proyecto, con
licencia propia.

- **Fase A:** menú principal → isla 3D con cámara en tercera persona. El héroe y los
  enemigos son sprites animados por estado. Un anciano da la misión con un diálogo con
  opciones. Hay 5 monedas (algunas sobre plataformas móviles), murciélagos que patrullan,
  slimes que persiguen y se derrotan saltando encima, y vida con corazones en pantalla. Al
  reunir las monedas se abre la puerta del faro, y al subir se pasa a la pantalla de victoria.
  Música y efectos, guardado al pasar por la hoguera. Menú de opciones (pantalla completa,
  volumen, teclas). Exportada a los tres sistemas.
- **Fase B:** la misma isla con modelos glTF animados, luces (atardecer con sombras y faro
  encendido), partículas (polvo, chispas, olas) y post procesado. Física con rampas y zonas,
  y enemigos que rodean obstáculos.

**Aceptación de la demo.**
- `motor-cli run examples/isla-del-faro/… --inputs <guion>` completa el juego (`status=won`)
  con un guion de entrada guardado en el repositorio. Ese test va en CI.
- La escena se abre, se edita y se prueba en Studio sin errores ni archivos que falten.
- El asistente de Studio puede cambiar algo de la demo con una frase ("haz que los slimes
  sean más rápidos") en un solo paso de deshacer.

---

## 8. Lo que queda a criterio del agente implementador

- La sintaxis final de cada línea DSL, siempre que cumpla la sección 1 y se mida su coste en
  tokens.
- Las bibliotecas concretas (audio, mando, física, glTF), con los criterios de 1.7.
- Dividir cada funcionalidad en varios PR si hace falta. Un PR por funcionalidad como
  mínimo; no mezclar funcionalidades en uno.
- Detalles de interfaz de Studio, siguiendo `docs/studio.md` y el tono de los mensajes.

**Siempre hay que consultar con el dueño del repositorio** antes de cambiar el
comportamiento de escenas existentes (por ejemplo, al cambiar la física en F12), añadir una
dependencia de pago o con licencia restrictiva, o fusionar cualquier rama.
