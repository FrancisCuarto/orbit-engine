# F6 — Cámaras del juego

Estado: diseño. Parte del roadmap de paridad con Godot
(`2026-12-18-godot-parity-roadmap.md`, F6). Se apoya en F3 (reglas), F7 (entrada con nombre) y
en la cámara 2D que sigue al jugador, que llegó con el juego Nova (#52). Las decisiones de este
documento son del planificador; el dueño delegó las decisiones de diseño (roadmap, sección 8).

## Intención

Que el autor decida desde dónde se ve su juego: una cámara detrás del personaje en 3D, una
lateral que no se sale del nivel en 2D, una fija que enseña el faro cuando se abre la puerta. Se
escribe en la escena, funciona igual en Studio y en el futuro reproductor, y sirve para
cualquier género.

## Qué hay hoy

- `motor_render::Camera`: la cámara de dibujo (3D con `eye`/`target`, 2D con `pan`/`zoom`).
- En Play, una escena **2D** sigue sola al primer `+ctrl_basic` (`StudioApp::follow_player`:
  `follow_2d`, `follow_height`, `level_bounds`). En **3D** se queda la cámara de editar.
- `capture_frame` usa siempre `Camera::for_mode`: no sigue a nadie.
- `+ctrl_basic` se mueve en los ejes del mundo: `fwd` es −Z, `right` es +X.

## Objetivos

- Línea `cam <id> …` en el DSL: seguir a una entidad o quedarse fija, en 2D y en 3D.
- Acciones de regla `camera(<id> [segundos])` y `shake(<segundos>)`.
- En 3D, con una cámara del juego, el jugador se mueve respecto a lo que ve: `fwd` es "hacia el
  fondo de la pantalla".
- `orbit`: en Play, el jugador gira la cámara de seguimiento arrastrando con el botón derecho.
- `capture_frame` acepta `camera=<id>`.
- Studio: sección **Cámaras** en Escena, con **Ver desde esta cámara**, sin escribir DSL.

## No objetivos (por ahora)

- Que la cámara no atraviese paredes, y `enter(...)` para cambiarla por zonas: necesitan los
  rayos y las zonas de F12. Con F6 se usa `touch(...)`.
- Seguir a varios jugadores, pantalla partida, recorridos con fotogramas clave (F18, F22).
- Girar la cámara con la palanca derecha del mando: F7 no tiene nombres para esa palanca.
- Capturar el puntero del ratón: lo decidirá `motor-player` (F1). En Studio se arrastra.
- `follow=:elemento`: se sigue a un id. Fuerza o forma del temblor configurables.

## Antiobjetivos

- Que cambie una escena existente. **Sin líneas `cam`, todo es como hoy**, byte a byte en el DSL
  y píxel a píxel en Play: la cámara 2D de #52 sigue igual y el 3D conserva la cámara de editar.
- Que lo que se ve cambie lo que pasa. Suavizado, transición, temblor, `zoom`, `fov` e
  inclinación nunca entran en la simulación.
- Que un atributo que no sirve se ignore en silencio: `dist` en una escena 2D es un error que
  dice qué usar.

## Enfoques considerados

1. **La cámara como entidad con componente** (`e cam1 +camera`), como un nodo de Godot. Obliga a
   darle figura y posición, aparece en sondas y choques, y mezcla aspecto con juego. Descartado.
2. **Todo en la simulación**, incluido el suavizado. Haría determinista algo que no lo necesita
   y engordaría el `World` y las partidas. Descartado.
3. **(Elegido) Declaración en el `World`, movimiento fuera.** `motor-core` conoce las líneas
   `cam`, cuál está activa y hacia dónde mira en horizontal (lo único que afecta al
   movimiento). `motor-render` calcula la vista con `GameCamera`, lógica pura sin GPU que
   usarán Studio y `motor-player`.

## Diseño

### Línea `cam`

```text
cam principal follow=jugador dist=9 pitch=-25
cam lateral follow=jugador bounds(-20,-5..40,15) deadzone(2,1)
cam faro at(10,6,-4) look=faro
```

`cam <id>` y **uno** de `follow=<entidad>` o `at(x,y[,z])`. El resto es opcional, en cualquier
orden, y los valores por defecto no se escriben.

| Atributo | Con | Modo | Defecto | Rango | Qué es |
| --- | --- | --- | --- | --- | --- |
| `dist=` | `follow` | 3D | 8 | 0.5 a 500 | distancia a lo que mira |
| `height=` | `follow` | 2D y 3D | 1 | −100 a 100 | cuánto por encima del centro de la entidad mira |
| `yaw=` | `follow` | 3D | 0 | entero, −360 a 360 | giro: 0 = cámara en +Z mirando a −Z; 90 = cámara en +X |
| `pitch=` | `follow` | 3D | −20 | entero, −89 a 89 | inclinación: negativo mira hacia abajo |
| `smooth=` | `follow` | 2D y 3D | 0.15 | 0 a 10 | segundos que tarda en alcanzar (0 = pegada) |
| `bounds(x1,y1..x2,y2)` | `follow` | 2D | los bordes del nivel, como hoy | mín < máx | lo que puede enseñar, por los cuatro lados |
| `deadzone(w,h)` | `follow` | 2D | 0,0 | ≥ 0 | caja en la que el objetivo se mueve sin mover la cámara |
| `orbit` | `follow` | 3D | no | — | el jugador la gira con el botón derecho del ratón (Tarea 5) |
| `look=<entidad>` o `look(x,y,z)` | `at` | 3D | 0,0,0 | — | a qué mira |
| `fov=` | ambos | 3D | 45 | 10 a 120 | ángulo de visión vertical |
| `zoom=` | ambos | 2D | 1 | 0.05 a 100 | 1 = 10 unidades de alto; 2 = el doble de cerca |

- **Orden canónico:** `scene`, `use`, `var`, `input`, `cam`, `def`, `e`, `on`. Dentro de la
  línea: `follow dist height yaw pitch smooth bounds deadzone` o `at look`, y luego `fov zoom
  orbit`. `at` se escribe con dos números si `z` es 0.
- **La primera línea `cam` es la cámara con la que empieza la escena.**
- **Validación.** Lo que se ve en la propia línea (rango, `dist` con `at`, faltan `follow` y
  `at`, o están los dos) es error de esa línea. Lo que depende del resto (la entidad existe, el
  atributo vale para el modo, `at` y `look` no son el mismo punto) se comprueba al final, como
  las reglas, así un parche puede crear la cámara antes que la entidad. Mensajes:
  `cam 'principal': entity 'jugador' does not exist` y
  `cam 'principal': dist is for 3d scenes, use zoom in 2d`.
- **Parches:** `cam <id> …` crea o reemplaza la línea entera en su sitio, como `var` y `def`;
  `cam <id> none` la borra. Borrar una entidad que una cámara nombra, o una cámara que una regla
  usa, falla y no cambia nada. El resumen suma `cams:N`.
- Los nombres de cámara van aparte de los ids de entidades: `cam faro … look=faro` es válido.

### Qué sabe la simulación

- `World.cams: Vec<Cam>` (DSL) y `LogicState.camera: Option<String>` (la activa; `None` = la
  primera). `active_cam(world)` responde cuál es.
- `camera(<id> [s])`: pone la activa y emite `SimEvent::CameraChanged { camera, seconds }`. Sin
  segundos es un corte. Si ya era la activa, no hace nada. Volver a la primera deja `None`. En un tick, gana la última.
- `shake(<s>)`: solo emite `SimEvent::Shake { seconds }`.
- Al cambiar de escena (`goto`) empieza la primera cámara de la escena nueva.
- **Partida guardada (F8):** línea `cam <id>` si la activa no es la primera. Si la escena ya no
  tiene esa cámara, se salta y cuenta en `skipped`. El formato sigue siendo `orbit-save 1`: es
  una línea opcional nueva, y las partidas anteriores se leen igual.
- **Sondas:** `inspect_world_summary` añade ` cams:principal*,faro` (`*` = activa).
  `simulate` lista `camera(faro)` y `shake(0.3)`.

### Movimiento respecto a la cámara (3D)

La orientación horizontal de la cámara **sí** entra en la simulación, porque decide hacia dónde
va el jugador. Sale solo de datos deterministas:

- `cam_back(world) -> Option<Vec2>`: vector unitario (x, z) que va de lo que se mira a la cámara.
  Con `follow` es `(sin yaw, cos yaw)`. Con `at` es `at − look` en horizontal, normalizado.
  `None` en 2D, sin `cam`, o si una cámara fija mira en vertical o ya no tiene a quién mirar. Si
  desaparece la entidad que se sigue, el `yaw` sigue valiendo y los controles no cambian.
- `+ctrl_basic` mueve `right · (back.z, −back.x) + (back − fwd) · back`. Con `yaw=0` da los ejes
  de hoy, exactos.
- **Mismo resultado en los tres sistemas:** `yaw` son grados enteros. Los múltiplos de 90 usan
  0 y ±1 exactos; el resto se calcula en `f64` y se redondea a `f32`. Una cámara fija no usa
  trigonometría, solo una raíz cuadrada.
- Una cámara **fija** que mira casi en vertical (`cam_is_vertical`) no tiene "fondo" horizontal:
  usa los ejes del mundo y dibuja −Z hacia arriba, lo natural en un juego visto desde arriba. Una
  de seguimiento siempre tiene fondo, el de su `yaw`, sea cual sea la inclinación.
- Durante una transición manda ya la cámara nueva. `facing_left` sigue saliendo de la tecla, así
  que el dibujo mira a la izquierda de la pantalla.
- **`orbit`:** el giro del ratón (arrastrar con el botón derecho: el izquierdo es `attack` por
  defecto) es entrada del jugador. `InputState` gana `look: i32` (grados
  enteros, 0 a 359), que se suma al `yaw` de la cámara activa si tiene `orbit`. En un guion:
  `0-200:fwd+look(90)`; si coinciden varios tramos, manda el último que tenga `look`. La inclinación con el ratón solo cambia la vista y no entra.

### Qué hace el dibujo (`GameCamera`, en `motor-render`)

`GameCamera` guarda lo justo entre fotogramas: si ya empezó, la altura de seguimiento 2D, la
transición y el temblor. `update(world, camera, aspect, dt)` mueve la `Camera` y dice si el juego
manda sobre la vista (`false`: 3D sin `cam`, o 2D sin `cam` ni jugador).

- **Seguimiento 3D:** el foco es la entidad más `height`; avanza `1 − e^(−dt/smooth)` del camino,
  y la cámara se coloca a `dist` con `yaw` y `pitch`.
- **Seguimiento 2D:** el de hoy (`follow_2d`, `follow_height` si el objetivo es un jugador), con
  `height`, `deadzone`, `zoom` y `bounds`. Los bordes automáticos del nivel dejan libre la parte
  de arriba, como hoy; unos `bounds` escritos limitan también por arriba.
- **2D sin `cam`:** seguimiento implícito del primer `+ctrl_basic` con los valores de hoy
  (`smooth` = 1/6, zoom el que tenga la vista). Es el mismo camino de código.
- **Transición:** mezcla la vista que había con la de la cámara nueva usando
  `algo::funcs::smoothstep`.
- **Temblor:** desplazamiento de hasta 0.25 unidades que se apaga, calculado con el tick (no con
  el reloj), y que se descuenta antes del siguiente cálculo para que no se acumule.
- Si la entidad seguida desaparece, la cámara se queda donde estaba.
- `camera_of(world, id, aspect)` da la vista quieta de una cámara, sin suavizado: la usan
  `capture_frame` y **Ver desde esta cámara**.

### Herramientas y agentes

- `apply_patch`: la línea `cam` y las dos acciones, en la forma más corta posible.
- `capture_frame` (MCP y asistente): parámetro opcional `camera`. Un id que no existe responde
  `camera 'x' does not exist; this scene has: principal, faro`. Sin él, lo de hoy.
- La descripción de `apply_patch` mide hoy 2553 bytes y un test la limita a 2600. F6 añade
  gramática que no cabe, así que el límite sube una sola vez, a 3000, para todo F6.
- Coste medido en `docs/token-benchmark.md`. Una escena sin `cam` no crece.

### Studio

- **Play**, **Probar juego** y **Paso** usan `GameCamera`. Reset devuelve la vista de editar.
  Al pasar de una escena con `cam` a una sin ninguna, la vista vuelve a la normal del modo.
- **Cámaras**, en la pestaña Escena, debajo de Controles. **Añadir cámara** crea una que sigue al
  jugador, o una fija desde la vista actual si no hay jugador. Cada una dice en una frase qué
  hace ("Sigue a jugador", "Quieta, mirando a faro"; la primera, "· al empezar") y se edita con
  listas y deslizadores: Sigue a, Distancia, Altura, Giro, Inclinación, Suavidad, Acercamiento.
  Botones: **Ver desde esta cámara**, **Usar la vista actual** (solo fijas), **Usar al empezar**
  y **Borrar**. Cada cambio es un parche y se deshace.
- **Reglas:** "cambiar a la cámara faro en 2 s" y "temblar la cámara 0.3 s".
- La guía (`docs/studio.md` y `docs/studio.en.md`) y Ayuda lo explican en los dos idiomas.

### Ejemplo

`examples/camaras/`: `escena.dsl` (3D: cámara en tercera persona, una fija que enseña el faro al
tocar una placa, y temblor) y `lateral.dsl` (2D: `bounds`, `deadzone` y `zoom`).

## Aceptación

- Round-trip y parches de todas las formas de `cam`, `camera(...)` y `shake(...)`; errores claros
  y mundo intacto.
- Posición de cámara calculada desde un `World`, sin GPU, en 2D y 3D.
- La cámara 2D implícita da los mismos números que la de #52 en una partida entera.
- Determinismo: dos partidas iguales con `cam`, `camera(...)` y `look(...)` dan el mismo `World`;
  sin `cam`, los tests de siempre pasan sin tocarlos.
- Guardar y cargar conserva la cámara activa.
- Studio: inspector de cámara y **Ver desde esta cámara**. Girar la vista después de ver desde una
  cámara vertical no la deja torcida. Todos los textos, en inglés y en español.
- fmt, clippy y tests pasan en los tres sistemas.

## Queda para el constructor

- Colocación exacta de los controles de **Cámaras** y textos finales de Ayuda.
