# F8 — Guardar y cargar partida

Estado: diseño. Parte del roadmap de paridad con Godot
(`2026-12-18-godot-parity-roadmap.md`, F8). Se apoya en F3 (acciones de reglas) y F4 (escenas,
`proyecto.orbit` y el corredor `change_scene`). Las decisiones de este documento son del
planificador; el dueño delegó las decisiones de diseño en el roadmap (sección 8).

## Intención

Que el jugador continúe donde lo dejó: en qué escena estaba, cuántas monedas tenía, cuánta
vida le quedaba, dónde estaba cada cosa y qué ya había destruido. Sirve para cualquier género:
una hoguera que guarda en un juego de plataformas, un "Continuar" en el menú, un "volver al
último guardado" al caerse.

## Objetivos

- Acciones de regla `save`, `save(<ranura>)`, `load` y `load(<ranura>)`.
- Opción `autosave` en la línea `game` de `proyecto.orbit`: guarda en la ranura `auto` cada vez
  que el juego entra en otra escena.
- Un archivo de partida en texto, en el estilo de líneas del DSL, con versión, que guarda solo
  lo que cambió respecto a la escena. Al cargarlo, el mundo queda **exactamente** igual que en
  el momento de guardar.
- Las partidas se guardan en la carpeta de datos del usuario, nunca junto a la escena ni dentro
  del juego exportado.
- Agentes: `simulate` y `motor-cli run` prueban guardar y cargar sin escribir en disco;
  `motor-cli run --saves <carpeta>` permite probar "salir y continuar" entre dos ejecuciones.
- Studio: las acciones en el editor de reglas, Play guarda y carga de verdad, y en
  **Escenas del juego** se activa el guardado automático y se borran las partidas guardadas.

## No objetivos (por ahora)

- Menú de partidas con botones (Continuar / Nueva partida / elegir ranura): necesita la
  interfaz del juego (F5). Con F8 un menú puede ser una escena con
  `on interact(:heroe cartel) -> load`.
- Un evento "hay partida guardada" para esconder un botón: llegará con F5 si hace falta.
- Guardar el estado de cámara, sonido o interfaz: son cosméticos (F2, F5, F6) o llegarán con su
  propia funcionalidad, que añadirá sus líneas al archivo de partida subiendo la versión.
- Nube, varias cuentas, cifrado.

## Antiobjetivos

- Que una escena crezca en tokens: una escena que no usa `save`/`load` queda igual, y el
  `World` del DSL no cambia (todo lo nuevo vive en `LogicState`, que no se serializa).
- Que la simulación deje de ser determinista: guardar y cargar ocurren **entre ticks**, en el
  corredor, como `goto`. La simulación pura solo anota la petición.
- Que una partida rota o antigua tumbe el juego: cargarla falla, el mundo no cambia, se emite
  `ActionFailed` y el juego sigue.
- Que el asistente o un agente lea o escriba archivos arbitrarios: las ranuras se validan como
  nombres de escena (letras ASCII, dígitos, `_` y `-`), la clave del juego pasa por la misma
  limpieza, y el asistente no recibe herramientas nuevas.

## Enfoques considerados

1. **Guardar el `World` entero con `serde`/JSON.** Simple y exacto, pero el roadmap pide no
   guardar la escena entera: si el autor corrige una regla y publica una versión nueva, una
   partida vieja traería la regla vieja. Además el JSON no es legible para los agentes.
   Descartado.
2. **Guardar dentro de `sim::step`.** Mete archivos en la simulación pura y rompe los tests sin
   disco. Descartado (el mismo motivo por el que F4 no carga escenas en `step`).
3. **(Elegido) Diferencias respecto a la escena, aplicadas por el corredor.** `save` y `load`
   anotan una petición en `world.logic`. Después del tick, `after_tick` (en el corredor de
   `project.rs`) vuelve a leer la escena desde la `SceneSource`, escribe las diferencias con
   `write_save` y las guarda en un `SaveStore` (carpeta o memoria). Cargar lee la escena
   guardada en la partida y le aplica las diferencias con `read_save`.

## Diseño

### Acciones

```text
on touch(:heroe hoguera) -> save
on touch(:heroe cofre) -> save(2)
on oob -> load
on interact(:heroe cartel) -> load(auto)
```

- `save` = `save(1)`; `load` = `load(1)`. El canónico escribe `save` / `load` para la ranura
  `1` y `save(<ranura>)` / `load(<ranura>)` para las demás.
- Ranura: 1 a 32 caracteres ASCII letras, dígitos, `_` y `-` (`validate_slot`). `auto` es la
  del guardado automático; se puede cargar (`load(auto)`) y también escribir a mano.
- En un tick, si varias acciones piden `save`, gana la última; igual con `load`. El resto de las
  acciones del tick se ejecuta normalmente.
- La simulación solo anota `world.logic.save = Some(ranura)` o `world.logic.load = Some(ranura)`.
  Sin corredor (por ejemplo `simulate` sin carpeta), la petición queda anotada y la herramienta
  lo informa, igual que un `goto` que no se pudo seguir.

### Orden después de cada tick (`after_tick`)

1. **Guardar**, si se pidió: se guarda el mundo al final de este tick, en su escena actual. Un
   `goto` pendiente del mismo tick **no** se guarda (la partida queda antes del cambio).
2. **Cargar**, si se pidió: si sale bien, el mundo se reemplaza y el `goto` pendiente se
   descarta. Si falla, el mundo no cambia y se sigue con el paso 3.
3. **Cambiar de escena** (`change_scene`, F4), solo si el juego sigue en marcha.
4. **Guardado automático**: si el paso 3 cambió de escena y el proyecto tiene `autosave`, se
   guarda la escena nueva (en su tick 0) en la ranura `auto`.

Guardar y cargar se atienden aunque el juego haya terminado (`won` / `lost`): así la interfaz
de F5 podrá ofrecer "volver al último guardado" en la pantalla de fin.

Eventos nuevos: `SimEvent::GameSaved { slot }` y
`SimEvent::GameLoaded { slot, scene, skipped }`. Los fallos salen como
`ActionFailed { rule: "save(2)" | "load", msg }`. Resumen de `simulate`: `saved(1)`,
`loaded(1 nivel2)` y `loaded(1 nivel2 skipped=2)`.

### En qué escena está el juego

El `World` no sabía de qué archivo salía. `LogicState` gana `scene: Option<String>` (nombre de
escena, sin `.dsl`). Lo pone `change_scene` al entrar en una escena y `read_save` al cargar; los
clientes lo ponen al empezar (la CLI desde el archivo, el MCP y Studio desde la escena abierta,
**Probar juego** desde la escena de inicio). Si falta (escena sin guardar), `save` falla con
"the scene has no file yet: save the scene first" y Studio dice "Guarda la escena para poder
guardar la partida".

### Archivo de partida

Texto, una cosa por línea, sin comillas. Ejemplo:

```text
orbit-save 1
scene nivel1
tick 1834
var monedas=3
carry llaves=1
gone moneda_1 moneda_3
e moneda_4 :moneda at(2,1)
s heroe pos(4.2500005,1.4,0) vel(0,-0.16349998,0) ground=1 hp=2 inv=31 face=left
s plat1 pos(3.1,2,0) pat=0.53125,back
touch heroe suelo
cond 1 var(monedas>=5)
held act
```

- Primera línea obligatoria `orbit-save <versión>` (hoy `1`, `SAVE_VERSION`). Sin ella: "not an
  Orbit Engine saved game". Versión mayor: "saved by a newer version of Orbit Engine (format
  N)". Versiones futuras traerán su conversión.
- Solo se escribe lo que difiere de la escena (los valores por defecto no se escriben):
  - `scene <nombre>` (obligatoria), `tick <n>`, `status won|lost` (solo si no es `playing`).
  - `var <nombre>=<valor>`: variables cuyo valor difiere del inicial.
  - `carry <nombre>=<valor>` y `carry_hp <n>`: lo que viaja entre escenas (F4,
    `logic.carried` / `logic.carried_hp`).
  - `gone <id>...`: entidades de la escena que ya no están (destruidas).
  - `e <línea de entidad canónica>`: entidades que la escena no tiene (creadas con `spawn`) o
    cuya línea DSL cambió durante el juego (por ejemplo con `p(puerta -col)`), sin contar la
    posición. Es la misma línea que escribe el serializador, así que entiende elementos y
    copias.
  - `s <id> ...`: estado de juego de una entidad que difiere del de la escena (o del de su
    línea `e`): `pos(x,y,z)`, `spawn(x,y,z)`, `vel(x,y,z)`, `ground=0|1`, `hp=<n>`,
    `inv=<ticks>`, `face=left|right`, `pat=<progreso>,fwd|back`.
  - `order <id>...`: solo si el orden de las entidades no es el que sale de aplicar lo anterior
    (las de la escena en su orden, las nuevas al final en orden de archivo).
  - `touch <a> <b>`, `cond 0|1 <evento var(...)>`, `held <acción>...`, `pending <id>...`: la
    contabilidad de las reglas (`LogicState`), para que la partida siga exactamente igual.
- Los números de estado de juego (`pos`, `vel`, `spawn`, variables, `pat`) se escriben
  **exactos** (`fmt_exact`: el formato más corto de Rust que vuelve al mismo `f32`), no con los
  4 decimales de `fmt_f32`. Es lo que hace que cargar dé el mismo mundo.
- Al cargar: se parte de la escena leída de la `SceneSource` y se aplican las líneas en orden.
  Las líneas que nombran algo que la escena ya no tiene (una entidad, una variable, un elemento
  de una línea `e`) se saltan y se cuentan en `skipped`: si el autor publicó una versión nueva
  del nivel, la partida carga lo que puede y lo dice. Cualquier otra línea rota hace fallar la
  carga entera, con el número de línea; el mundo no cambia.
- La escena de base es la del disco. En Studio, si la escena tiene cambios sin guardar, la
  partida se guarda y se carga respecto a la versión del disco (se avisa en la barra de estado).

### Dónde se guardan (`SaveStore`)

```rust
pub trait SaveStore {
    fn read(&self, slot: &str) -> Result<Option<String>, String>;
    fn write(&mut self, slot: &str, text: &str) -> Result<(), String>;
    fn slots(&self) -> Vec<String>;
}
pub struct MemSaves { pub slots: Vec<(String, String)> }  // tests, simulate, motor-cli run
pub struct DirSaves { /* carpeta */ }                       // Studio, motor-cli run --saves, F1
```

- `DirSaves` escribe `<carpeta>/<ranura>.save` con archivo temporal y renombrado (un corte de luz
  no deja media partida).
- Carpeta del usuario: `saves_dir_in(<carpeta de datos>, <juego>)` =
  `<datos>/OrbitEngine/games/<juego>/saves`. La carpeta de datos la da el cliente (`dirs::data_dir()`
  en Studio; F1 hará lo mismo en `motor-player`), así `motor-core` no gana dependencias y sus
  tests nunca tocan la carpeta real. `<juego>` = `game_key(&DirSource)`: el nombre del proyecto,
  o el de la carpeta de la escena si no hay proyecto, pasando ambos por la misma limpieza a
  `[A-Za-z0-9_-]` (cualquier otro carácter pasa a `_`; vacío → `"game"`), y `saves_dir_in`
  aplica la misma limpieza a `<juego>`, de modo que la ruta queda siempre dentro de
  `<datos>/OrbitEngine/games/` y es válida en Windows.
- `simulate` (MCP y asistente) y `motor-cli run` usan `MemSaves` nuevo en cada ejecución: guardar
  y cargar en la misma partida funciona, y nada se escribe en disco. `motor-cli run
  --saves <carpeta>` usa `DirSaves` en esa carpeta.

### Proyecto

```text
game La_isla_del_faro start=menu autosave
keep monedas hp
```

`Project.autosave: bool`, palabra opcional al final de la línea `game`, que el canónico
escribe solo si está activa. `SceneSource::autosave()` (por defecto `false`) la expone al
corredor; `MemSource` gana el campo `autosave` para los tests.

### Herramientas y agentes

- `apply_patch`: la lista de acciones suma `save[(slot)], load[(slot)] (saved game, slot default
  1)`; unos 15 tokens.
- `simulate`: sus eventos suman `saved(...)` / `loaded(...)`. Sin carpeta del juego, una petición
  pendiente se informa: `; save(1) not followed: save the scene in the game's folder first`.
- Sin herramientas nuevas: guardar se comprueba con `simulate`. El asistente sigue sin acceso a
  archivos.
- Sondas: nada nuevo en la escena; las acciones salen en las reglas como hoy.

### Studio

- Editor de reglas: acciones **guardar la partida** y **cargar la partida**, con un campo
  opcional "ranura". Frases: "guardar la partida", "guardar la partida en la ranura 2",
  "cargar la partida", "cargar la partida de la ranura auto".
- Play y **Probar juego** guardan y cargan de verdad, en la carpeta del usuario del juego. Barra
  de estado: "Partida guardada (ranura 1)", "Partida cargada (ranura 1, escena nivel2)",
  "No hay ninguna partida guardada en la ranura 1", "No se pudo cargar la partida: …".
  Reset vuelve a la escena de antes de Play, como siempre; no borra partidas.
- **Escenas del juego**: casilla "Guardar la partida al cambiar de escena" (`autosave`, se
  escribe en `proyecto.orbit` al instante, como `keep`), y una línea "Partidas guardadas: 1,
  auto" con el botón **Borrar partidas guardadas**.
- `docs/studio.md` y la pestaña Ayuda explican las acciones y dónde quedan las partidas.

### Documentación y ejemplo

- `docs/dsl-spec.md`: acciones `save`/`load`, `autosave` en el proyecto, y una sección del
  archivo de partida y del orden después de cada tick.
- README: una línea en las funciones y `motor-cli run --saves`.
- `examples/guardado/`: `proyecto.orbit` con `autosave`, `nivel1.dsl` con una hoguera que guarda
  y un vacío que carga la última partida (`on oob -> load`), y `nivel2.dsl` con la meta.

## Aceptación

- Test de core: jugar N ticks, guardar, seguir, cargar, y el mundo queda igual que al guardar
  (sin contar `events` ni `input`); y desde ahí, con la misma entrada, igual que la partida
  original M ticks después.
- Round-trip de `save`, `save(2)`, `load`, `load(auto)` y de `autosave` en el proyecto.
- Tests de partidas rotas: sin cabecera, versión futura, línea desconocida, número roto; la carga
  falla con mensaje claro y el mundo no cambia. Una partida que nombra entidades que la escena
  ya no tiene carga con `skipped`.
- Test del corredor: guardar y luego `goto` en el mismo tick guarda la escena de antes; cargar
  otra escena reemplaza el mundo; `autosave` escribe `auto` al cambiar de escena.
- Test de CLI con el ejemplo: termina `status=won` y lista `saved(1)` y `loaded(1 nivel1)`; con
  `--saves` y un `1.save` roto, informa el fallo y no se cae.
- Tests de Studio (lógica pura): frases de las acciones, casilla de `autosave`, Play guarda y
  carga con `MemSaves`.
- fmt, clippy y tests pasan en los tres sistemas.

## Queda para el constructor

- Ubicación exacta de la casilla y de la línea de partidas en "Escenas del juego".
- Textos finales de la pestaña Ayuda.
