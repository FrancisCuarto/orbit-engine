# F7: entrada configurable (diseño)

Fecha: 2026-12-20 · Encargo: `2026-12-18-godot-parity-roadmap.md` §F7 · Rama: `feature/entrada-configurable`

## Por qué

Hoy el motor tiene seis acciones fijas (`left right fwd back jump act`). Las teclas están
escritas dentro de Studio (WASD/flechas, Espacio, E) y no hay mando ni ratón. Un juego de
cualquier género necesita sus propias acciones (disparar, correr, agacharse, pausa), poder
elegir las teclas y jugar con mando. Es también la base de F5 (menús con `pause`), F2
(sonidos al pulsar) y F1 (el reproductor exportado).

## Objetivos

- Acciones con nombre, cada una asignada a teclas, botones del ratón y del mando, escritas en
  el DSL con una línea por acción.
- Ocho acciones de serie con teclas de serie. Una escena sin líneas `input` funciona
  exactamente igual que hoy.
- Acciones propias que se usan en reglas: `on press(dash) -> …`.
- Entrada scriptada (`simulate`, `motor-cli run --inputs`) con cualquier acción por nombre.
- Mando en Studio (gilrs) y botones del ratón durante ▶ Probar.
- Studio: sección **Controles** en la pestaña Escena para ver y cambiar las teclas sin
  escribir DSL. Cada cambio es un parche y se puede deshacer.

## No objetivos (quedan para después)

- Posición del ratón y su rayo sobre la escena (F12).
- Pantalla del jugador para cambiar teclas y guardarlas en su configuración (F1, el
  reproductor).
- Líneas `input` comunes a todo el juego en `proyecto.orbit`. Por ahora cada escena declara
  las suyas.
- Eventos al soltar una acción o condiciones "mientras se mantiene" (`release`, `held`).

## Anti-objetivos

- Que cambie el resultado de una escena o un script de entrada existentes.
- Que la simulación dependa del orden de un `HashMap`: los conjuntos de acciones son
  ordenados (`BTreeSet`).
- Que una escena sin controles propios crezca en tokens: las acciones de serie no se
  escriben.

## Lenguaje

```text
input jump=Space,PadA
input dash=Shift,PadB
input attack=J,MouseLeft,PadX
```

- Línea de escena `input <acción>=<tecla>,<tecla>…`. Va después de las líneas `var` y antes
  de `def`/`e`, en el orden del archivo. Una acción no puede aparecer dos veces.
- **Acciones de serie y sus teclas:**

  | Acción | Teclas |
  | --- | --- |
  | `left` | `A,Left,PadLeft,StickLeft` |
  | `right` | `D,Right,PadRight,StickRight` |
  | `fwd` | `W,Up,PadUp,StickUp` |
  | `back` | `S,Down,PadDown,StickDown` |
  | `jump` | `Space,PadA` |
  | `attack` | `J,MouseLeft,PadX` |
  | `interact` | `E,PadY` |
  | `pause` | `Escape,PadStart` |

  Una línea `input` de una acción de serie **reemplaza** sus teclas. Cualquier otro nombre
  crea una acción propia. Los nombres siguen las reglas de los nombres de variable.
- **Nombres de teclas** (exactos, sin distinguir mayúsculas al leer y escritos en su forma
  canónica):
  - Teclado: `A`–`Z`, `0`–`9`, `F1`–`F12`, `Space Enter Escape Tab Backspace Shift Ctrl Alt
    Up Down Left Right`.
  - Ratón: `MouseLeft MouseRight MouseMiddle`.
  - Mando: `PadA PadB PadX PadY` (posiciones de Xbox), `PadLB PadRB PadLT PadRT PadStart
    PadSelect PadUp PadDown PadLeft PadRight`, y la palanca izquierda `StickLeft StickRight
    StickUp StickDown`. La palanca cuenta como pulsada a partir de la mitad de su recorrido
    (zona muerta 0.5, como en Godot 4).
  - Una misma tecla puede servir a varias acciones.
- **Parches:** `input dash=Shift,PadB` crea o reemplaza (conserva su posición).
  `input dash=` borra una acción propia, o devuelve una de serie a sus teclas de serie. Borrar
  una acción que usa una regla falla, igual que borrar una variable usada.
- **Reglas:** evento nuevo `press(<acción>)`. Se dispara en el tick en que la acción pasa de
  suelta a pulsada. `interact(a b)` sigue igual y usa la acción `interact`. Una regla con una
  acción que no existe es un error.
- **Entrada scriptada:** `0-30:right+dash` acepta cualquier nombre. `act` sigue valiendo como
  `interact`, así los scripts de hoy no cambian. `simulate` y `motor-cli run` fallan con un
  mensaje claro si el script nombra una acción que la escena no tiene.

## Núcleo (motor-core)

- `World.inputs: Vec<InputBinding { action, keys }>`: solo las líneas escritas, en el orden
  del archivo.
- Funciones: `effective_bindings(world) -> Vec<(acción, teclas)>` (las de serie con sus
  reemplazos, y después las propias), y `has_action(world, nombre)`.
- `InputState` pasa a ser `{ held: BTreeSet<String> }` con `press(nombre)`/`is_held(nombre)`.
  Se serializa con serde como lista ordenada. Los controladores leen `left right fwd back
  jump`.
- `LogicState.prev_act` pasa a ser `prev_held: BTreeSet<String>`. Detectar flancos para
  `press(...)` e `interact(...)` sale de comparar `held` con `prev_held`.
- El núcleo no sabe nada de teclado: solo valida los nombres de teclas. La traducción de
  tecla física a acción la hace quien lee el hardware (Studio, y más adelante el reproductor).

## Studio

- Cada fotograma de ▶ Probar, Studio arma el `InputState` con `effective_bindings` de la
  escena: teclas (egui), botones del ratón (solo con el puntero sobre la vista) y mando
  (gilrs, el primero conectado). No lee nada mientras un campo de texto tiene el foco.
- **Controles** (pestaña Escena): una fila por acción con sus teclas en botones pequeños
  (`×` quita una), **＋ Tecla** (espera la próxima tecla, botón del ratón o del mando y la
  añade), **Restablecer** en las de serie modificadas, y un campo **Nueva acción**. Todo pasa
  por parches de `patches.rs`.
- Textos en español con nombres legibles: `Space` → "Espacio", `PadA` → "Mando A",
  `MouseLeft` → "Clic izquierdo".
- Ayuda y `docs/studio.md`: sección "Controles".

## Agentes

- Descripción de `apply_patch` (motor-tools) con `input` y `press(...)`. `docs/dsl-spec.md`
  con una sección nueva.
- `simulate` acepta acciones propias en `inputs`.

## Enfoques considerados

1. **Acciones con nombre en el DSL y conjunto ordenado en el núcleo (elegido).** Es el
   diseño de `InputMap` de Godot (acción → lista de eventos, zona muerta por acción)
   adaptado al DSL. El núcleo sigue determinista y sin dependencias de hardware.
2. **Ampliar la estructura de booleanos con más campos fijos.** Es lo más barato, pero no
   permite acciones propias, que es lo que pide F7.
3. **Teclas solo en la configuración de Studio, fuera de la escena.** Rompe "todo es DSL": un
   agente por MCP no podría ver ni cambiar los controles, y el juego exportado no los
   tendría.

De Godot se toma el diseño (acciones, eventos y zona muerta 0.5), no el código. Por eso F7 no
añade aviso de licencia. El aviso llegará con el primer código portado (cámara, F6).

## Dependencias

- `gilrs` en `motor-studio`. En Linux enlaza `libudev`, presente en cualquier escritorio. CI
  instala `libudev-dev` para compilar.

## Aceptación

- Test de compatibilidad: todos los ejemplos y los scripts de entrada de los tests actuales
  dan el mismo resultado.
- Ida y vuelta del DSL con líneas `input`. Errores de tecla desconocida, acción repetida y
  nombre inválido.
- Reglas `press(dash)` disparadas por un script con `dash`, solo en el flanco.
- Parches `input` con deshacer y el bloqueo al borrar una acción usada.
- Studio: los parches de Controles, la traducción tecla → acción con una escena que cambia
  `jump`, y los nombres en español.
