# F3 Lógica de juego: eventos, variables y acciones — diseño

Fecha: 2026-12-19 · Funcionalidad: F3 de `2026-12-18-godot-parity-roadmap.md` · Rama:
`feature/game-logic` · Estado: aprobado por el dueño ("Si me parece bien")

## Intención

Hoy un juego de Orbit Engine solo reacciona a tres cosas (meta, peligro, caerse) con tres
respuestas (ganar, perder, reaparecer), y hay una regla por cosa. Con eso no se puede sumar
puntos, abrir una puerta, quitar vida ni crear enemigos. F3 añade la lógica de juego
**declarativa y escrita en el DSL**, para que la entiendan quienes no programan (Studio la
muestra como frases) y los agentes (pocas líneas, pocos tokens).

El dueño añadió una condición al aprobarlo: **el motor tiene que servir para cualquier tipo de
juego**, no solo para juegos de plataformas. Por eso los eventos y las acciones son piezas
generales: no dependen de saltar, del controlador `+ctrl_basic` ni de la etiqueta `goal`.

## Objetivos

- Variables de escena (`var`), vida (`+hp`), y reglas `on <evento> -> <acción>, <acción>…`
  con eventos y acciones nuevos.
- Todo es DSL: se guarda, se deshace en Studio, se usa por MCP y hace round-trip.
- La simulación sigue siendo determinista.
- Studio: panel de reglas con frases y listas desplegables, lista de variables y vida en el
  inspector. Todo pasa por parches y se puede deshacer.
- IA: sondas, `simulate` y descripciones de herramientas conocen las novedades.

## Fuera de alcance (llegan con otras funcionalidades, como acciones nuevas sobre esta base)

`sound(...)` (F2), `say(...)`/`talk(...)` (F5), `goto(...)` (F4), `save`/`load` (F8),
`enter`/`exit` de zonas (F12), entrada configurable (F7: aquí solo se añade la tecla
interactuar).

## Anti-objetivos

- Un lenguaje de programación escondido: nada de bucles, funciones ni expresiones libres.
- Escenas que crecen en tokens sin usar F3: una escena sin `var`, `+hp` ni reglas nuevas se
  serializa exactamente igual que hoy.
- Resultados distintos entre `motor-cli run`, `simulate` y el Play de Studio.
- Reglas pensadas solo para plataformas.

## Enfoques considerados

1. **Reglas declarativas en el DSL** (elegido, la propuesta de la hoja de ruta). Compactas
   para agentes, Studio las puede mostrar como frases, y el determinismo es fácil de
   garantizar.
2. **Un lenguaje de scripts embebido (Lua o Rhai).** Más potente, pero los usuarios no
   programan, cuesta más tokens, es difícil de mostrar como frases y de mantener determinista.
   Descartado.
3. **Grafo visual de nodos (como Blueprints).** Bonito en Studio, pero no es texto compacto
   y los agentes lo editarían mal. Descartado.

Para identificar las reglas en los parches se eligió **una regla por evento**, como hoy: el
evento completo con sus argumentos (`touch(:heroe :moneda)`) es la clave. Escribir la misma
regla otra vez la reemplaza y `-> none` la borra. Una regla lleva varias acciones, así que
no hacen falta reglas con nombre (la alternativa `on@nombre …`, descartada por ser más
larga y más difícil de explicar).

## DSL

```text
scene isla mode=2d
var monedas=0
var llaves=0 max=3
def heroe @rect(1,1) +dyn +col +ctrl_basic +hp(3)
def moneda @circle(0.3) col(#ffd700)
e heroe1 :heroe at(0,1)
e puerta @rect(1,2) at(8,1) +static +col
on touch(:heroe :moneda) -> destroy(other), add(monedas 1)
on touch(:heroe +pinchos) -> hurt(self)
on interact(:heroe viejo) -> set(llaves 1)
on var(monedas>=5) -> p(puerta -col col(#00ff00))
on every(10) -> spawn(:murcielago at(4,3))
on dead(:heroe) -> lose
on goal -> win
```

### Variables

- `var <nombre>=<número> [max=<número>]`. El número es un `f32` escrito con `fmt_f32`
  (`3`, `0.5`). `max` limita `set` y `add` (sin `max`, sin límite).
- Nombres: letras (con tildes y ñ), dígitos y `_`; no empiezan por dígito.
- Parche: `var monedas=2` crea o cambia el valor inicial; `var monedas none` la borra. Borrar
  una variable que usa alguna regla es un error que nombra la regla.
- Orden canónico: `scene`, `var` (en orden de declaración), `def`, `e`, `on`.

### Vida

- `+hp(<n>)`, con n entero ≥ 1, es la vida máxima. Al empezar, la vida actual es igual a la
  máxima. Puede ir en un `def` (es comportamiento). Las copias la cambian con `+hp(n)` o la
  quitan con `-hp`. Se escribe después de `+ctrl_basic` y antes de `+patrol`.
- La vida actual y la invulnerabilidad son de la partida: no se escriben en el DSL.
- Quien tiene vida y toca un `+hazard` pierde 1 punto automáticamente (con
  invulnerabilidad). Las reglas `on hazard -> …` siguen funcionando como hoy.

### Eventos

Selector `<sel>`: un id, `:elemento` o `+etiqueta`.

| Evento | Se dispara | `self` / `other` |
| --- | --- | --- |
| `start` | en el primer tick de la partida | — |
| `touch(<sel> <sel>)` | cuando dos cosas **empiezan** a tocarse (cajas que se solapan o están a ≤ 0,02 de distancia) | la que encaja con el primer selector / la otra |
| `interact(<sel> <sel>)` | al pulsar interactuar con el primero a ≤ 1 unidad del segundo | primero / segundo |
| `var(<nombre><op><número>)` con `< <= > >= == !=` | cuando la condición **pasa a cumplirse** | — |
| `timer(<s>)` | una vez, a los `s` segundos | — |
| `every(<s>)` | cada `s` segundos | — |
| `dead(<sel>)` | cuando la vida de algo llega a 0 | lo que murió |
| `goal`, `hazard`, `oob` | como hoy | el actor / la meta o el peligro |

Los segundos se pasan a ticks con `round(s × 60)` (mínimo 1). En el DSL se guardan como se
escribieron.

### Acciones

Se separan con `,` y se ejecutan en orden. `<x>` es `self`, `other` o un id.

| Acción | Qué hace |
| --- | --- |
| `win`, `lose` | como hoy |
| `respawn` / `respawn(<x>)` | vuelve al inicio (`self` si no se indica) |
| `set(<var> <n>)`, `add(<var> <n>)` | cambia una variable (respeta `max`) |
| `destroy(<x>)` | borra la entidad de la partida |
| `spawn(:<elemento> [at(x,y[,z])])` | crea una copia en `at` o, sin `at`, donde está `self`. El id es `<elemento>_<k>` con el menor `k` libre |
| `p(<x> <tokens de p>)` | aplica un parche `p` en la partida (`p(puerta -col)`) |
| `hurt(<x> [n])` | quita `n` de vida (1 por defecto) si no es invulnerable; da 1 s de invulnerabilidad |
| `heal(<x> [n])` | suma `n` de vida (1 por defecto), sin pasar del máximo |

- `on <evento> -> none` borra la regla de ese evento.
- Al parsear y al aplicar parches se comprueba que existen las variables, los elementos y
  los ids fijos que usan las reglas. Si una línea falla, el mundo queda intacto, como hoy.
- Una acción que falla en la partida (borrar algo que ya no existe) no rompe el juego: se
  ignora y deja un evento `ActionFailed`.

## Simulación

- La lógica corre en el paso 8 de `sim::step`, en este orden fijo:
  1. Daño automático por `+hazard` a quien tiene vida.
  2. Reglas que no son `var` ni `dead`, en orden de archivo. Cada regla recorre sus
     coincidencias en orden de entidades (pares por índice `(i, j)`).
  3. Reglas `dead` para lo que llegó a 0 de vida en este tick.
  4. Reglas `var`, evaluadas con los valores que dejaron las anteriores.
  Lo que provoca una fase posterior (por ejemplo, una muerte por `hurt` en la fase 4) se
  procesa en el tick siguiente.
- El estado de la partida está en `World` (tipo `LogicState`, con `serde(default)` y fuera
  del DSL): valores actuales de las variables, pares que se tocan, último valor de cada
  condición, tecla interactuar del tick anterior, vida e invulnerabilidad. Todo está en `Vec`
  ordenados, nunca en `HashMap`.
- Las variables se leen del DSL al cargar. Lo que cambie en Play afecta a la partida, y Reset
  devuelve la escena de antes de Play, como hoy.
- Una entrada nueva, `InputState::act`: la tecla **E** en Studio y `act` en
  `InputScript` (`"30:act"`).
- `SimEvent` nuevos: `Touch`, `Interact`, `VarChanged`, `Destroyed`, `Spawned`, `Hurt`,
  `Dead`, `ActionFailed`. `simulate` los resume en forma compacta, por ejemplo
  `var(monedas=3) destroyed(moneda2) hurt(heroe1 2/3)`.

## IA

- `inspect_world_summary`: ` vars:monedas=2,vida=3` (solo si hay variables).
  `get_entity_state`: ` hp=2/3` y ` invuln`.
- Descripción de `apply_patch` en `motor-tools` (la usan MCP y el asistente): sintaxis de
  `var`, `+hp`, eventos y acciones, en pocas líneas.
- `simulate` y `motor-cli run --inputs` aceptan `act`.
- El asistente aprende a crear reglas por la misma descripción (no hacen falta herramientas
  nuevas).

## Studio (en español, en tú)

- **Reglas:** en el panel de Escena, la lista de reglas como frases ("Cuando **heroe** toque
  **moneda** → borrar lo tocado, sumar 1 a monedas"), con botones para editar y borrar, y
  **Añadir regla**. El editor tiene una lista desplegable para el evento, listas para elegir
  qué cosa (entidades, elementos y etiquetas de la escena) y filas de acciones que se pueden
  añadir y quitar. Al confirmar, genera la línea `on …` y la aplica con `EditSession::apply`
  (un paso de deshacer).
- **Variables:** lista con nombre, valor inicial y máximo; añadir, cambiar y borrar.
- **Inspector:** casilla **Vida** con su número.
- **Play:** la barra de estado muestra las variables y la vida del jugador mientras se juega.
- La pestaña Ayuda y `docs/studio.md` explican las reglas y la tecla E.

## Documentación y ejemplos

- `docs/dsl-spec.md` (en inglés): gramática completa, orden de evaluación y orden canónico.
- `examples/logica/`: una escena 2D (monedas, puerta y enemigo) y una escena 3D vista desde
  arriba sin saltos ni gravedad (el controlador mueve una entidad sin `+dyn`), para que se
  vea que no es solo para plataformas.
- Banco de tokens: las escenas que no usan F3 no cambian. Se mide el tamaño de la
  descripción de `apply_patch` antes y después, y se anota en `docs/token-benchmark.md`.

## A criterio del implementador

Nombres internos de tipos y funciones, distribución exacta de los widgets, textos de error
(en Studio, en español y sin jerga), y archivos de prueba.
