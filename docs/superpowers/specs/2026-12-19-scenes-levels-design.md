# F4 — Varias escenas, niveles y proyecto

Estado: diseño. El dueño dijo "Metele, seguí nomás" y delega las decisiones, así que las de
este documento son decisiones del constructor salvo que se indique otra cosa. Parte del
roadmap de paridad con Godot (`2026-12-18-godot-parity-roadmap.md`, F4).

## Intención

Un juego de verdad tiene más de una pantalla: varios niveles, una pantalla de fin, habitaciones
conectadas por puertas. Hoy cada `.dsl` es un mundo aislado y la única forma de "terminar"
es `win`/`lose`. F4 permite pasar de una escena a otra conservando lo que haga falta
(monedas, vida), sin depender del tipo de juego: sirve igual para niveles de plataformas,
habitaciones de una aventura vista desde arriba o etapas de un juego de puzles.

También es la base de F8 (guardar partida: hay que saber en qué escena estás) y de F1
(exportar: hay que saber qué escenas forman el juego y cuál es la primera).

Requisito del dueño que aplica: el motor funciona para cualquier género, y los agentes gastan
la menor cantidad posible de tokens.

## Objetivos

- Archivo de proyecto opcional `proyecto.orbit` con el nombre del juego, la escena de inicio
  y las variables que se conservan.
- Acción de regla `goto(<escena>)` y `goto(<escena> at=<id>)`.
- La simulación de cada escena sigue pura; un "corredor" de juego en `motor-core` hace el
  cambio entre ticks y lo usan la CLI, el MCP, el asistente y Studio.
- Studio: sección **Escenas del juego** (lista, abrir, crear, marcar inicio, qué se
  conserva), botón **Probar juego** desde la escena de inicio, y la acción "ir a la escena"
  en el editor de reglas. Play sigue los cambios de escena y Reset vuelve a la escena que
  estabas editando.
- Agentes: `simulate` informa el cambio de escena (`scene(nivel2)`); `load_scene` dice si la
  escena es parte de un proyecto, en una línea; `motor-cli run proyecto.orbit` juega desde el
  inicio.

## No objetivos (por ahora)

- **Elementos compartidos entre escenas (`use elementos.dsl`)**: va en un PR propio justo
  después (F4b). Cambia el guardado (dos archivos) y el panel Elementos; mezclarlo aquí
  duplica el riesgo. Mientras tanto cada escena tiene sus `def`.
- Menús con botones: necesitan la interfaz del juego (F5). Con F4 un "menú" puede ser una
  escena con una regla `on interact(...) -> goto(nivel1)` o `on timer(3) -> goto(nivel1)`.
- Escenas en subcarpetas: todas las escenas de un proyecto están en la carpeta de
  `proyecto.orbit`, junto a su única carpeta `assets/`.
- Transiciones visuales (fundidos): fase B.

## Antiobjetivos

- Que una escena deje de poder abrirse y probarse sola. Cada `.dsl` sigue siendo
  independiente; sin proyecto todo funciona como hoy.
- Que el asistente o un agente pueda leer o escribir archivos arbitrarios: los nombres de
  escena se validan (sin `..`, sin rutas, sin extensión distinta de `.dsl`).
- Gastar tokens en escenas que no usan proyecto: ninguna salida cambia para ellas.

## Enfoques considerados

1. **El `goto` carga el archivo dentro de `sim::step`.** Simple, pero mete lectura de
   archivos en la simulación, rompe los tests puros y obliga a pasar rutas por todas partes.
   Descartado.
2. **Mundo de "juego" con todas las escenas cargadas a la vez.** Permite volver a una escena
   con su estado, pero cambia el `World`, el DSL y cada herramienta. Demasiado para lo que
   piden los niveles; volver con estado es tarea de F8.
3. **(Elegido) La regla pide el cambio y un corredor lo hace entre ticks.** `goto` deja
   `world.logic.goto = Some(..)`; después del tick, `change_scene` carga la escena destino
   desde una `SceneSource` (rasgo con una implementación de carpeta), copia lo que se
   conserva y reemplaza el mundo. La simulación sigue pura y cada cliente decide de dónde salen
   las escenas (los tests usan escenas en memoria).

## Diseño

### Archivo de proyecto

`proyecto.orbit`, en la carpeta de las escenas, mismo estilo de líneas que el DSL:

```text
# comentarios con #
game La_isla_del_faro start=nivel1
keep monedas hp
```

- `game <nombre> start=<escena>`: obligatoria, una sola. El nombre usa `_` en lugar de
  espacios (Studio los muestra como espacios).
- `keep <nombre>...`: opcional. Nombres de variables; la palabra `hp` significa "la vida del
  jugador" (entidades con control y `+hp`). Varias líneas `keep` se suman; el formato canónico
  escribe una sola.
- Una escena se nombra por su archivo sin `.dsl` (`nivel1` = `nivel1.dsl`). El parser acepta
  también `nivel1.dsl` y el canónico lo escribe sin extensión. Nombres válidos: letras ASCII,
  dígitos, `_` y `-`.
- Serializador canónico, con round-trip, en `motor-core/src/project.rs`.
- Si no hay `proyecto.orbit`, `goto` igual funciona con los `.dsl` de la misma carpeta, y no
  se conserva nada.

### Acción `goto`

- `goto(nivel2)`: al terminar el tick, el juego pasa a `nivel2.dsl`, con su estado inicial.
- `goto(nivel2 at=puerta)`: además, cada jugador (entidad con control) de la escena nueva
  aparece en la posición de la entidad `puerta` de esa escena.
- `goto(<la misma escena>)` reinicia el nivel desde el archivo.
- Si en un tick varias acciones piden `goto`, gana la última. El resto de las acciones del
  tick se ejecuta normalmente.
- El parser valida el nombre (`validate_scene_ref`). Que el archivo exista no se puede
  comprobar al parsear (el core no sabe la carpeta): lo comprueba el cambio y el chequeo de
  proyecto.

### Corredor (`motor-core/src/project.rs`)

```rust
pub trait SceneSource {
    fn load(&self, scene: &str) -> Result<World, String>;
    fn keep(&self) -> &[String];
}
pub struct DirSource { /* carpeta + Project opcional */ }
pub fn change_scene(world: &mut World, src: &dyn SceneSource) -> Option<SimEvent>;
pub fn simulate_game(world, ticks, dt, script, src) -> Vec<SimEvent>;
```

- `change_scene` toma `world.logic.goto`; si no hay, no hace nada.
- Conserva: para cada nombre de `keep`, el valor actual (de la escena o de lo arrastrado). Si
  la escena nueva declara la variable, toma ese valor (recortado a su `max`); si no, el valor
  viaja guardado en `world.logic.carried` y reaparece en la próxima escena que la declare. Así
  una escena de "fin" sin variables no pierde las monedas.
- `hp`: la vida actual del primer jugador con vida pasa a los jugadores con vida de la escena
  nueva (recortada a su máximo).
- Éxito: el mundo se reemplaza y se emite `SimEvent::SceneChanged { scene }`.
- Fallo (archivo que no existe, escena rota, `at` que no existe): el mundo no cambia y se
  emite `ActionFailed { rule: "goto(nivel2)", msg }`, como cualquier acción que falla en F3.
- Nada en el `World` del DSL cambia: `goto` y `carried` viven en `LogicState`, que no se
  serializa.
- El tick de la escena nueva empieza en 0 (sus `timer` cuentan desde que entras). El guion de
  entrada (`--inputs`) sigue contando desde el inicio de la partida.
- `chequear` (`check_project`) recorre las escenas de la carpeta y devuelve avisos: `start`
  que no existe, `goto` a escenas que no existen, `at=` a entidades que no existen, `keep` de
  variables que no declara ninguna escena.

### Herramientas y agentes

- `apply_patch`: la descripción suma `goto(scene[ at=id])` (unos 10 tokens).
- `simulate` (MCP y asistente): sigue los cambios de escena si el cliente le pasa una
  `SceneSource`; el resumen de eventos suma `scene(nivel2)`. El mundo del agente no cambia
  (`simulate` juega una copia, como ya hace).
- `load_scene`: si la escena está en un proyecto, la respuesta suma una línea:
  `project La_isla_del_faro start=nivel1 keep=monedas,hp scenes=nivel1,nivel2,fin` y, si los
  hay, los avisos del chequeo. Sin proyecto la respuesta no cambia. **No** agregamos una
  herramienta `project_info` (el roadmap la proponía): cada herramienta nueva cuesta tokens en
  cada pedido y esta línea dice lo mismo.
- `motor-cli run` sigue los `goto` desde la carpeta de la escena, y acepta `proyecto.orbit`
  para jugar desde la escena de inicio.
- El asistente de Studio usa la carpeta de la escena abierta como `SceneSource`. Sigue sin
  poder abrir, guardar ni listar archivos.

### Studio

- **Play** sigue los `goto`: la escena nueva reemplaza al mundo de juego, la barra de estado
  dice "Ahora en la escena nivel2". **Reset** vuelve a la escena que estabas editando, como
  hoy. Guardar durante Play guarda la escena que estabas editando.
- **Probar juego** (botón en la barra de arriba, solo si hay proyecto): arranca un Play desde
  la escena de inicio. La escena abierta en el editor no cambia; Reset vuelve a ella.
- Sección **Escenas del juego** en la pestaña Escena, debajo de Reglas:
  - Lista de las escenas de la carpeta, con ★ en la de inicio y la abierta resaltada. Clic
    abre la escena (con el aviso de cambios sin guardar que ya existe).
  - **Nueva escena…**: pide un nombre, crea `<nombre>.dsl` con el mismo modo 2D/3D que la
    actual y la abre. Si no había proyecto, crea `proyecto.orbit` con la escena actual como
    inicio (nombre del juego = nombre de la carpeta).
  - **Usar como inicio** en la escena abierta.
  - "Al cambiar de escena se conserva:" casillas para cada variable de la escena y para
    "la vida del jugador".
  - Avisos del chequeo de proyecto en lenguaje simple ("La regla de nivel1 va a la escena
    nivel3, que no existe").
  - Estos cambios escriben `proyecto.orbit` al instante (no son parte de la escena ni de
    Deshacer). Lo documentamos.
- Editor de reglas: acción **ir a la escena** con una lista de las escenas de la carpeta y un
  campo opcional "aparecer en" (id de entidad). Frase: "ir a la escena nivel2 (en puerta)".

### Documentación y ejemplo

- `docs/dsl-spec.md`: acción `goto` y sección del archivo de proyecto.
- `docs/studio.md`: Escenas del juego, Probar juego.
- README: una línea en las funciones y `motor-cli run proyecto.orbit`.
- `examples/proyecto/`: `proyecto.orbit`, `nivel1.dsl`, `nivel2.dsl` (entra por una puerta) y
  `fin.dsl` (sin variables; gana al empezar si llegaste con 3 monedas o más).

## Aceptación

- Round-trip de `proyecto.orbit` y de `goto` en sus dos formas; errores claros para nombres
  inválidos.
- Test de core: una partida con guion pasa por tres escenas en memoria, conserva `monedas`
  (incluso a través de una escena que no la declara) y la vida, y aparece en `at=`.
- Test: `goto` a una escena que no existe deja el mundo igual e informa el fallo.
- Test de herramientas: `simulate` informa `scene(...)`; `load_scene` agrega la línea de
  proyecto solo cuando hay proyecto.
- Test de CLI con el ejemplo: `run proyecto.orbit` termina ganado.
- Tests de Studio (lógica pura): frase de la acción, escribir `keep` y `start`, crear escena.
- fmt, clippy y tests pasan en los tres sistemas.

## Queda para el constructor

- Ubicación exacta de la sección en el panel y textos finales de Studio.
- Cómo se ve el aviso de cambios sin guardar al pasar de escena (reusar el existente).
