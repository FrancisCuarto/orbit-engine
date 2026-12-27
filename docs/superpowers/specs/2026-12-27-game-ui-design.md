# F5 — Interfaz dentro del juego, primera entrega

Estado: diseño. Parte del roadmap de paridad con Godot
(`2026-12-18-godot-parity-roadmap.md`, F5, **primera entrega**). Se apoya en F3 (reglas), F4 (escenas),
F7 (entrada) y en el bucle de Play compartido de F1 (`motor-player`, #91). Las decisiones de este
documento son del planificador; el dueño delegó las decisiones de diseño (roadmap, sección 8).

## Intención

Que un juego tenga su menú, su marcador y su pantalla de fin: "Monedas: 3 de 5" arriba, una barra de
vida, un botón **Jugar**, una pausa. Se escribe en la escena, se hace en Studio sin escribir nada, se
usa con teclado, ratón y mando, y es igual en Play y en el juego exportado.

## Qué hay hoy

- `motor-player/src/hud.rs` dibuja siempre lo mismo: corazones, todas las variables y un cartel al
  ganar o perder. Nada de eso se puede cambiar.
- El menú de pausa y de fin (`menu.rs`) solo existe en el juego exportado, con cuatro opciones fijas.
  El Play de Studio no lo tiene: pide pulsar Reset.
- Las portadas de los ejemplos son carteles PNG y un portal al que hay que andar.

## Objetivos

- Líneas `ui` en la escena: texto con variables, barras y botones que ejecutan acciones de reglas.
- Cuatro pantallas: en el juego, pausa, al ganar y al perder. Sin líneas `ui`, valen unas por defecto.
- Acciones nuevas `restart` (empezar de nuevo) y `quit` (salir del juego).
- Una pantalla de inicio con un clic en Studio.
- Los agentes pulsan botones en `simulate` y en `motor-cli run`.

## No objetivos (por ahora)

- Diálogos (`dlg`, `talk`, `say`), `image`, `panel`, `icon(...)` y letra propia: segunda entrega.
- Menú de opciones, volúmenes y resolución: F26. Traducir los textos del juego: F21.
- Mostrar u ocultar un elemento según una variable, animarlo o cambiarlo desde una regla.
- Que `capture_frame` dibuje la interfaz: ver "Límites conocidos".

## Antiobjetivos

- Que cambie una escena sin `ui`: su texto y su simulación son los de hoy, byte a byte, y sigue
  viendo su marcador automático.
- Que quien juega se quede encerrado en una pantalla sin salida.
- Que pausar, el tamaño de la ventana o el ratón cambien el resultado de una partida.

## Enfoques considerados

1. **La pausa y los menús, dentro de la simulación.** Todo se podría probar con un guion, pero
   `pause` ya es una acción que las escenas usan en reglas: cambiaría juegos que ya existen, y las
   partidas guardadas tendrían que recordar menús. Descartado.
2. **Menús hechos en Rust y la escena solo cambia textos.** Barato, pero no deja hacer un menú propio.
   Descartado.
3. **(Elegido) Una sola clase de elemento.** Las pantallas por defecto son también elementos `ui`, creados
   por código cuando la escena no trae los suyos. Hay un solo camino para dibujar, elegir y pulsar, y
   Studio puede copiar la pantalla por defecto a la escena para cambiarla. Pulsar un botón ejecuta sus
   acciones **entre dos ticks**, así que es determinista y vale también con el juego en pausa o acabado.

## Diseño

### DSL

```text
ui marcador text(Monedas: {monedas} de {monedas.max})
ui vida bar(hp) top-right
ui titulo text(La isla del faro) center size=64
ui jugar button(Jugar) -> goto(nivel1)
ui seguir button(Seguir) screen=pause
ui otra button(Otra vez) screen=lost -> restart
```

`ui <id> <qué> [<sitio>] [at(x,y)] [size=N] [w=N] [col(#rrggbb)] [screen=pause|won|lost] [-> <acción>[, …]]`

- **Qué:** `text(<texto>)`, `bar(<variable>)` o `button(<texto>)`. El texto admite tildes, `ñ`, `¿¡` y espacios;
  los paréntesis tienen que ir por parejas. Se guarda sin espacios al principio ni al final.
- **`{variable}`** escribe su valor y **`{variable.max}`** su máximo. `{hp}` y `{hp.max}` son la vida del
  jugador (como en `keep`), 0 si no tiene. Una variable que no existe o una llave suelta es un error.
- **`bar(...)`** necesita `hp` o una variable con `max`.
- **Sitio:** `top-left top top-right left center right bottom-left bottom bottom-right`. Por defecto,
  `top-left` para texto y barra en el juego; `center` para los botones y para todo lo de las otras pantallas.
- **Sin `at`**, los elementos del mismo sitio y pantalla forman una **columna**, en el orden del archivo.
  Así un menú de tres botones son tres líneas sin una sola coordenada. **Con `at(x,y)`** el elemento
  sale de la columna y se coloca a esa distancia del sitio; `x` crece a la derecha e `y` hacia abajo.
- **Medidas** en píxeles de una pantalla de **720 de alto**. Se escalan con la vista: igual en la ventana
  pequeña de Studio que en 4K. Es la resolución de diseño que F26 hará configurable.
- `size` (8 a 200): alto de la letra, 24; grosor de una barra, 18. `w` (16 a 1280): ancho de la barra, 200;
  ancho mínimo del botón, 260; en un texto, dónde pasa a otra línea (sin `w`, en el borde).
  `col`: letra `#f4f4f8`, barra `#ff4d6d`, fondo del botón `#2f5fd0`.
- **`screen`:** en qué pantalla sale. Sin él, en el juego.
- **Acciones:** las de las reglas; `self` es el jugador, como en `press(...)`. Solo los botones las llevan. Un
  botón sin acciones solo vale en la pausa: cierra el menú y ya está.
- **Sitio en el archivo:** después de `cam` y antes de `def`. Orden dentro de la línea: el de arriba.
- **Parches:** `ui <id> …` crea o reemplaza la línea entera en su sitio; `ui <id> none` la quita. Las referencias
  se comprueban al final del parche, como las de reglas y cámaras.
- `id`: letras, cifras y `_`, como una variable. Es independiente de los nombres de entidades.

### Pantallas

| Pantalla | Cuándo | Por defecto |
| --- | --- | --- |
| juego | mientras se juega | corazones y variables, como hoy |
| pausa | Esc o Start | "Pausa", Continuar, (Pantalla completa), Empezar de nuevo, Salir |
| ganar / perder | `win` / `lose` | "¡Ganaste!" / "Perdiste", Jugar otra vez, Salir |

- Si la escena trae algo para una pantalla, se ve lo suyo y no lo de por defecto.
- **Siempre hay salida:** si lo suyo no incluye ningún botón, se añaden debajo los de por defecto. Esc y Start
  abren y cierran la pausa en cualquier pantalla, como hoy en el juego exportado.
- En pausa, al ganar y al perder se siguen viendo debajo los textos y las barras del juego, no sus botones.
- Pulsar cualquier botón de la pausa la cierra (menos Pantalla completa).
- Una **pantalla de inicio** es una escena con botones y sin jugador. No hace falta nada nuevo.

### Pulsar

- **Ratón:** clic. Si el ratón está sobre un botón, `MouseLeft` no llega al juego.
- **Teclado y mando:** flechas, WASD, cruceta o palanca para elegir; Intro o A para pulsar (no Espacio:
  es saltar). Funciona en la pausa, al ganar, al perder y en las escenas **sin jugador**. En un nivel
  con jugador esas teclas mueven al personaje y los botones se pulsan con el ratón.
- La tecla que usa un menú no llega al juego hasta que se suelta (ya es así hoy).
- **En un guion:** `30:click(jugar)` pulsa el botón antes del tick 30. Uno que no existe o no está en pantalla da
  `failed(click(jugar): …)`. Los de la pausa se pueden pulsar en cualquier momento de la partida. Los de por
  defecto no están en la escena y no se pulsan desde un guion.

### Simulación

- `press_button` ejecuta las acciones con el mismo código que las reglas y atiende enseguida `save`, `load` y
  `goto`. En una partida acabada `goto` sí funciona desde un botón ("Volver al menú"), aunque desde una
  regla se siga ignorando.
- Una vida de 0 no pasa a la escena que abre un botón: se empieza con la de esa escena.
- Entrar en un menú (escena sin jugador y con botones en la pantalla del juego) no autoguarda: Continuar vuelve al último nivel, no al menú.
- **`restart`** vuelve al mundo con el que empezó la partida, sin conservar nada (`goto` conserva lo de `keep`).
  La simulación emite `Restarted` y quien lleva la partida repone ese mundo: funciona en una escena sin guardar.
- **`quit`** emite `Quit`: el juego exportado se cierra, Studio hace Reset y `simulate` se detiene.
- Las dos sirven también en reglas: `on dead(:heroe) -> restart`. `on start -> restart` es un error: no
  empezaría nunca.
- Volver a un nivel con `goto` conserva lo de `keep`; para empezar de cero está `restart`.
- Nada de esto cambia el formato de las partidas guardadas.

### Agentes

- `inspect_world_summary`: ` ui:marcador,vida buttons:jugar`, solo lo que está en pantalla.
- `simulate` y `motor-cli run` listan `click(jugar)`, `restart` y `quit`.
- `apply_patch` mide 3231 bytes y un test la limita a 3250: el límite sube **una vez**, a 3950, para F5.
  Mientras Play no dibuje la interfaz lleva "Not drawn yet", como se hizo con el sonido.

### Studio

- **Interfaz**, en Escena, debajo de Reglas: la lista por pantallas, **➕ Añadir** (Texto, Barra, Botón) y, al abrir
  un elemento, su texto (con un menú para meter una variable), sitio, tamaño, ancho, color, orden y, en un
  botón, "Al pulsarlo", con el mismo editor de acciones que las reglas.
- **Personalizar** copia a la escena la pantalla por defecto de la pausa, de ganar o de perder.
- La vista enseña la interfaz al editar, con una lista para elegir pantalla, y sus elementos se
  **arrastran**. Todo son parches y se deshace.
- **Crear pantalla de inicio**, en Escenas del juego: una escena `inicio` con el nombre del juego, Jugar y
  Salir (y Continuar si el juego guarda solo), puesta como inicio.

### Ejemplo

`examples/interfaz/`: un menú, un nivel 2D con marcador y barra de vida, y pantallas propias al ganar y
al perder.

## Aceptación

- Round-trip y parches de `ui`; errores claros y mundo intacto. Una escena sin `ui` no cambia.
- Un guion pulsa Jugar, gana, pulsa "Volver al menú" y acaba en el menú; dos veces da lo mismo.
- Un test de render dibuja la interfaz sobre el juego y comprueba píxeles.
- Los tests del menú de hoy siguen comprobando lo mismo.
- En Studio, la pausa, ganar, jugar otra vez y salir funcionan sin Reset, también en una escena sin guardar.
- Cada edición de la interfaz se deshace en un paso. Todos los textos, en inglés y en español.
- fmt, clippy y tests pasan en los tres sistemas.

## Límites conocidos

- `capture_frame` no dibuja la interfaz: vive en `motor-player`, que necesita bibliotecas de ventana y de
  mando que el servidor MCP no debe llevar. El agente la comprueba con `inspect_world_summary` y `simulate`.
- Un nivel con jugador no se maneja con mando en sus botones sueltos; se resuelve con `on press(...)`.
