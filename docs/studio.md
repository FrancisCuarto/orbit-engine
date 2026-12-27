# Guía de Orbit Engine Studio

*[In English](studio.en.md)*

Orbit Engine Studio es la aplicación de escritorio para crear y probar juegos con Orbit Engine.
Puedes armar una escena con el ratón, probarla al instante y pedirle cambios a una
IA para que los haga por ti. No hace falta saber programar.

## Instalar

Descarga el instalador de tu sistema desde
[la página de Orbit Engine](https://ivorbitgames.online/herramientas/orbit-engine):

- **Windows:** abre `OrbitEngine-Windows-Setup.exe`. No pide permisos de administrador. Si
  Windows avisa de que no conoce el programa, pulsa **Más información** y **Ejecutar de todas
  formas**.
- **macOS:** abre `OrbitEngine-macOS.dmg` y arrastra **Orbit Engine Studio** a Aplicaciones. Si
  macOS no lo deja abrir la primera vez, ve a **Ajustes del Sistema → Privacidad y seguridad** y
  pulsa **Abrir igualmente**.
- **Linux:** en Ubuntu o Debian, instala `OrbitEngine-Linux.deb`. En otras distribuciones, da
  permiso de ejecución a `OrbitEngine-Linux.AppImage` y ábrelo.

La primera vez, Studio crea la carpeta **Orbit Engine** en tus documentos: ahí te propone guardar
tus juegos y ahí tienes los **Ejemplos**, que puedes cambiar sin miedo. Para jugar a la demo, pulsa
**Nova (nova-es)** en los ejemplos de la lista de [proyectos](#proyectos). Desinstalar Orbit Engine no borra esa carpeta.

Si compilas el código, abre Studio con `cargo run -p motor-studio -- examples/minigame.dsl`. Si no
indicas un archivo, Studio muestra la lista de [proyectos](#proyectos).

### Idioma

Studio está en español e inglés. La primera vez usa el idioma de tu computadora; cámbialo cuando
quieras con el menú de la barra de arriba.

## Proyectos

Al abrir Studio ves los juegos que hay en tu computadora. Un proyecto es una carpeta con un archivo
`proyecto.orbit`. Cada fila muestra el nombre del juego, su carpeta y cuándo cambió por última vez.
Primero van los que abriste hace poco.

- **Abrir un juego:** haz doble clic, o elígelo y pulsa **Abrir** o Enter. Se abre en su escena de
  inicio.
- **Buscar:** escribe parte del nombre o de la carpeta. Con la flecha abajo pasas a la lista.
- **Nuevo proyecto…** crea una carpeta con una primera escena vacía, en 2D o 3D.
- **Abrir escena…** abre cualquier archivo `.dsl`, aunque no esté en un proyecto.
- **Agregar carpeta…** añade un proyecto a mano. Si la carpeta no es un proyecto, Studio busca
  dentro de ella, ahora y las próximas veces.
- **Quitar de la lista** solo lo oculta: nunca borra archivos. Para verlo otra vez, usa **Agregar
  carpeta…** o abre una de sus escenas.
- **Escena de demostración** abre una escena de prueba sin archivo.
- Abajo están los **ejemplos** que vienen con Studio.

Para volver desde el editor, pulsa **Proyectos** en la barra de arriba. Si tienes cambios sin
guardar, Studio pregunta antes. Si abres un archivo `.dsl` con doble clic o desde la terminal, Studio
va directo a esa escena.

### Cómo busca Studio los proyectos

Studio busca solo, sin frenar la ventana, y recuerda la lista para la próxima vez. **Volver a buscar**
lo repite cuando quieras.

- Mira tu carpeta personal y los discos conectados, hasta 8 carpetas de profundidad. Si un juego está
  más adentro, usa **Agregar carpeta…**.
- Solo lee: no cambia nada y nada sale de tu computadora.
- No entra en carpetas ocultas o del sistema, discos de red, enlaces, ni carpetas de archivos
  generados como `node_modules` o `target`. Tampoco muestra los juegos ya exportados.
- En **macOS**, el sistema pide permiso para leer el Escritorio, Documentos, Descargas y los discos
  externos. Por eso Studio solo mira ahí si pulsas **Buscar en más lugares**.

| Si ves… | Qué significa |
| --- | --- |
| "La carpeta no está" | El juego se movió, se borró o está en un disco que no está conectado. Conecta el disco, o quítalo de la lista. |
| "Su archivo proyecto.orbit está dañado" | Studio no puede saber en qué escena empieza. Usa **Abrir escena…** para abrir una de sus escenas. |

Si usas git: un juego que está en varias copias del mismo repositorio hechas con `git worktree`
aparece una sola vez, el de la carpeta principal. Si solo está en las copias, aparece la que cambió
más recientemente. Una copia que abriste o agregaste a mano siempre tiene su propia fila. Los clones
separados cuentan como proyectos distintos.

## Las pestañas

| Pestaña | Para qué sirve |
| --- | --- |
| **Escena** | Ver el juego, elegir entidades y editarlas. Es donde pasas la mayor parte del tiempo. |
| **Elementos** | Los personajes y objetos de tu juego (héroe, enemigos, monedas…) y sus imágenes. |
| **Ideas** | Tablero para anotar qué quieres que tenga el juego (personajes, reglas, estética). |
| **Agentes** | Conectar las IA que puede usar el asistente. |
| **Ayuda** | Resumen de cómo se usa Studio, lista de atajos y la versión que tienes. |

Arriba está la barra de herramientas y abajo la barra de estado, que te dice si estás
**Editando** o **Jugando**, el instante del juego (tick), cuántas entidades hay y el último
mensaje (por ejemplo "Guardado: nivel1.dsl").

## Editar una escena

Una escena está hecha de **entidades**: el suelo, el jugador, una plataforma, la meta…

1. **Elegir una entidad:** haz clic sobre ella en la vista o en la lista de la izquierda.
   La entidad elegida se ve más clara. Haz clic en un espacio vacío para soltarla.
2. **Cambiarla en el inspector:**
   - **Tamaño, posición y rotación:** arrastra los números a izquierda o derecha, o haz
     clic y escribe un valor. La rotación va en grados.
   - **Color:** haz clic en el cuadro de color.
   - **Comportamiento:**
     - *Fijo*: no se mueve nunca (suelos, paredes).
     - *Con gravedad*: cae y choca.
     - *Sólido*: las demás cosas chocan con él.
     - *Controlado por el jugador*: se mueve con WASD o flechas y salta con Espacio.
     - *Patrulla*: va y viene entre dos puntos (*Desde* y *Hasta*) a la *Velocidad* que elijas.
   - **Etiquetas:** palabras que dan significado a la entidad. `goal` la convierte en meta y
     `hazard` en peligro. Puedes inventar las tuyas (`enemigo`, `moneda`…), sin espacios.
   - **🗑 Borrar entidad:** la quita de la escena (se puede deshacer).
3. **Añadir entidades:** el botón **➕ Añadir** ofrece, arriba, los **Elementos del juego**
   (ver [Elementos e imágenes](#elementos-e-imágenes)) y, abajo, **Piezas básicas** listas
   para usar: Caja, Esfera, Rectángulo, Círculo, Jugador, Plataforma móvil, Meta y Peligro.
   La nueva entidad aparece donde mira la cámara y queda elegida para que la ajustes.
4. **Reglas del juego** y **Variables** (al final del panel): qué pasa en tu juego. Mira
   [Reglas del juego](#reglas-del-juego).
5. **Escenas del juego**: los niveles y pantallas de tu juego. Mira
   [Varias escenas](#varias-escenas).

### Deshacer

Todo cambio, hecho a mano o por la IA, se puede deshacer:

- **↩ Deshacer** o **Ctrl+Z**.
- **↪ Rehacer** o **Ctrl+Shift+Z** / **Ctrl+Y**.

Arrastrar un número cuenta como un solo paso, aunque lo hayas movido mucho. Studio
recuerda hasta 100 pasos.

## Probar el juego

- **▶ Play** arranca el juego. Mueve al jugador con **WASD** o las **flechas**, salta con
  **Espacio** e interactúa con **E**. Con un **mando** conectado también puedes jugar: palanca
  o cruceta para moverte, **A** para saltar. Puedes cambiar todas las teclas en
  [Controles](#controles).
- **⏸ Pausa** lo detiene sin perder dónde estaba.
- **⏭ Paso** avanza un solo instante. Sirve para mirar un choque en detalle.
- La música y los sonidos del juego se oyen con **▶ Play** y **▶ Probar juego**. **⏸ Pausa** los
  detiene y ▶ Play los sigue; **⏭ Paso** no hace ruido. Si tu computadora no tiene sonido, el
  juego funciona igual, en silencio.
- **⟲ Reset** devuelve la escena **exactamente a como estaba antes de Play**, con tus
  ediciones incluidas, aunque no las hayas guardado. No borra las partidas guardadas.

Mientras juegas no se puede editar: el inspector se ve gris y dice "Pulsa ⟲ Reset para
editar". Si ganas o pierdes según las reglas, la vista muestra un cartel grande y el juego
se detiene hasta que hagas Reset.

En un juego **2D**, la cámara **sigue al jugador** mientras juegas: se mueve suave, no
salta con cada salto y no muestra lo que hay fuera del nivel (a los lados ni debajo del
suelo más bajo). Reset devuelve la cámara a donde la tenías para editar.

Si la escena tiene **cámaras propias**, Play y **⏭ Paso** muestran el juego desde ellas, en 2D y en
3D: una puede seguir al jugador y otra quedarse quieta enseñando un lugar. Una regla puede
**cambiar de cámara** (de golpe o en unos segundos) y **temblar la cámara** (en 3D, solo si la
escena tiene una). Mientras el juego corre, arrastrar en la vista no las mueve, salvo que la cámara
deje que el jugador la gire: entonces se gira arrastrando con el **botón derecho**. En 3D el jugador
camina según lo que ves: adelante es hacia el fondo de la pantalla. Se crean y se ajustan en
[Cámaras](#cámaras). Hay dos ejemplos en `examples/camaras/`: `escena.dsl` (3D) y
`lateral.dsl` (2D). Una escena **3D** sin cámaras se ve desde donde la dejaste al editar.

Arriba a la izquierda de la vista aparece el **marcador** del juego: los corazones del
jugador (si tiene vida) y cada variable con su valor, por ejemplo **Núcleos 1/3** (el `/3`
sale del máximo de la variable). Los nombres se escriben como en la escena, con mayúscula y
con espacios en lugar de `_`.

## Reglas del juego

Las reglas dicen qué pasa mientras se juega. Se leen como frases:

> Cuando un heroe toque un moneda: borrar lo tocado, sumar 1 a monedas

Están al final del panel de **Escena**. Cada regla tiene **✏** para editarla y **×** para
borrarla. Todo se puede deshacer con **Ctrl+Z**.

### Crear una regla

1. Pulsa **Añadir regla**.
2. Elige **cuándo** pasa:
   - **Al empezar** la partida.
   - **Cuando algo toque algo**: elige quién y qué. Puede ser una entidad concreta, todas
     las copias de un elemento ("un moneda") o todo lo que tenga una etiqueta ("algo con la
     etiqueta pinchos"). Pasa una vez, cuando empiezan a tocarse.
   - **Cuando alguien interactúe (tecla E)**: el jugador pulsa **E** cerca de algo (a menos
     de 1 unidad), por ejemplo para abrir un cofre o hablar con alguien.
   - **Al pulsar un control**: el jugador pulsa una acción, por ejemplo **atacar** o una tuya
     como **correr** (mira [Controles](#controles)). En las acciones, **eso** es el jugador.
   - **Cuando una variable llegue a un valor**, por ejemplo "monedas ≥ 3".
   - **A los … segundos** (una vez) o **Cada … segundos**.
   - **Cuando algo se quede sin vida**.
   - **Al tocar la meta**, **Al tocar un peligro** o **Al caerse**.
3. Elige **qué hacer**. Puedes poner varias acciones con **Añadir acción**:
   ganar, perder, volver al inicio, sumar a una variable o ponerla en un valor, borrar algo,
   crear una copia de un elemento, quitar o dar vida, cambiar algo (por ejemplo `-col`
   para que una puerta deje de ser sólida), **ir a otra escena** (mira
   [Varias escenas](#varias-escenas)), **guardar la partida**, **cargar la partida** (mira
   [Guardar y cargar partida](#guardar-y-cargar-partida)), **reproducir un sonido** (mira
   [Sonido y música](#sonido-y-música)), **empezar de nuevo** (vuelve al principio sin
   conservar nada) y **salir del juego** (en Studio hace Reset).
4. Pulsa **Guardar regla**.

En las acciones, **eso** es quien provocó la regla (el que toca, el que interactúa, el que se
quedó sin vida) y **lo tocado** es la otra cosa.

Solo hay una regla por cada "cuándo": si guardas otra con el mismo, reemplaza a la anterior.

### Variables

Las variables son números del juego: monedas, llaves, tiempo… Escribe un nombre en
**Variables** y pulsa **Añadir variable**. Cada variable tiene su **valor al empezar** y,
si quieres, un **máximo**. Las reglas las cambian mientras juegas y **⟲ Reset** las vuelve al
valor inicial.

No puedes borrar una variable, un elemento o una entidad que use alguna regla: primero
cambia o borra esa regla.

### Vida

Marca **Vida** en el inspector para que algo pueda recibir daño, y elige cuánta tiene. Tocar
un **peligro** le quita 1, y después tiene un segundo en que no le pasa nada. Cuando llega a
0 se dispara la regla "Cuando … se quede sin vida".

Mientras juegas, la barra de abajo muestra las variables y la vida del jugador, por ejemplo
`monedas 2 · vida 3/3`.

Hay dos escenas de ejemplo en `examples/logica/`: `monedas.dsl` (2D, con cofre, puerta y
reloj) y `vista_superior.dsl` (3D visto desde arriba, sin saltos).

## Controles

En **Controles**, en el panel de **Escena**, están las **acciones** del jugador y las teclas,
botones del ratón y del mando de cada una:

| Acción | De serie |
| --- | --- |
| izquierda / derecha | A / D, flechas, cruceta o palanca del mando |
| adelante / atrás (3D) | W / S, flechas, cruceta o palanca del mando |
| saltar | Espacio, Mando A |
| atacar | J, clic izquierdo, Mando X |
| interactuar | E, Mando Y |
| pausa | Esc, Mando Start |

- **+** añade una tecla: pulsa la tecla o el botón del mando que quieras, o haz clic sobre
  la escena para un botón del ratón. **Cancelar** deja de esperar.
- Pulsa una tecla con **×** para quitarla (cada acción conserva al menos una).
- **Restablecer** devuelve una acción de serie a sus teclas de siempre.
- Escribe un nombre en **nueva acción** (por ejemplo `correr`) y pulsa **Añadir acción**;
  después pulsa la tecla que quieras. Úsala en una regla **Al pulsar un control**.
  **Borrar** la quita, si ninguna regla la usa.

Los controles se guardan en la escena y todo se puede deshacer con **Ctrl+Z**. Mientras
escribes en un campo de texto, las teclas no mueven al jugador.

## Cámaras

En **Cámaras**, en el panel de **Escena**, debajo de Controles, eliges desde dónde se ve el juego.
**➕ Añadir cámara** crea una que sigue al jugador o, si no hay jugador, una quieta que enseña lo
mismo que la vista en ese momento. Cada cámara dice qué hace ("Sigue a jugador", "Quieta, mirando a
faro") y la primera dice **al empezar**: con ella empieza la escena. Ábrela para cambiarla:

- **Sigue a** elige a quién sigue. En 3D ajustas la **Distancia**, el **Giro** alrededor, la
  **Inclinación** (negativa mira hacia abajo) y el **Ángulo**, que es cuánto abarca. En 2D ajustas el
  **Acercamiento**. En los dos casos, la **Altura** a la que mira y la **Suavidad**: los segundos que
  tarda en alcanzarlo (0 = pegada).
- **Quieta** se queda en su **Posición**. En 3D **mira a** un punto o a una entidad, aunque se mueva.
- **El jugador puede girarla con el botón derecho** (3D) deja mirar alrededor mientras se juega.
- **Ver desde esta cámara** lleva la vista a donde está. No cambia nada del juego.
- **Usar la vista actual** pone una cámara quieta donde está la vista: muévela hasta que te guste y
  púlsalo.
- **Usar al empezar** la pone la primera y **Borrar** la quita, si ninguna regla la usa.

Para cambiar de una a otra mientras se juega, usa una [regla](#reglas-del-juego): por ejemplo, "Al
tocar jugador a palanca: cambiar a la cámara faro". Todo se puede deshacer con **Ctrl+Z**.

## Varias escenas

Un juego puede tener varias escenas: niveles, habitaciones, una pantalla final. Cada una es
un archivo `.dsl` y todas van **en la misma carpeta**, con una sola carpeta `assets/` para
las imágenes. Cada escena se puede abrir y probar sola, como siempre.

La sección **Escenas del juego**, al final del panel de **Escena**, muestra las escenas de la
carpeta. La que estás editando aparece marcada y la primera del juego dice **(inicio)**.

- **Nueva escena…**: escribe un nombre (sin espacios, por ejemplo `nivel2`) y pulsa
  **Crear**. Studio la crea vacía, con la misma vista 2D o 3D, y la abre. La primera vez
  también crea el archivo del juego, `proyecto.orbit`, con la escena actual como inicio.
- Haz clic en una escena para abrirla. Si tienes cambios sin guardar, Studio pregunta si
  quieres **Guardar y abrir**, **Abrir sin guardar** o **Cancelar**.
- **Usar como inicio**: el juego empezará en la escena que estás editando.
- **Al cambiar de escena se conserva**: marca las variables (por ejemplo `monedas`) y **la
  vida del jugador** que pasan a la siguiente escena. Lo que no marques empieza de nuevo en
  cada escena. Si una escena no tiene esa variable, el valor espera a la siguiente que sí la
  tenga.
- Si algo no va a funcionar (una regla va a una escena que no existe, o a un lugar que esa
  escena no tiene) aparece un aviso en naranja.

Estos ajustes se guardan **al instante** en `proyecto.orbit` y no se deshacen con Deshacer.

Para pasar de escena, crea una regla con la acción **ir a otra escena**: elige la escena y, si
quieres, escribe en **aparecer en** el nombre de algo de esa escena (por ejemplo `entrada`).
El jugador aparece ahí, y si se cae vuelve ahí.

- **▶ Play** sigue los cambios de escena: la barra de abajo dice "Ahora en la escena …".
  **⟲ Reset** vuelve a la escena que estabas editando.
- **▶ Probar juego** (en la barra de arriba, cuando el juego tiene `proyecto.orbit`) juega
  desde la escena de inicio. Tu escena abierta no cambia.

Hay un ejemplo de tres escenas en `examples/proyecto/`: un nivel 2D, un nivel 3D visto desde
arriba al que entras por una puerta, y una pantalla final.

En `examples/sonido/` hay un juego de dos niveles con música y sonidos: ábrelo con
`cargo run -p motor-studio -- examples/sonido/nivel1.dsl`.

**Nova** (`examples/nova-es/`) es el juego de demostración completo: un plataformas 2D con
pixel art, pantalla de título, un nivel largo y un final. Ábrelo con
`cargo run -p motor-studio -- examples/nova-es/inicio.dsl` y pulsa **Probar juego**. Ver
`examples/nova-es/LEEME.md`.

**Faro Astral** (`examples/faro_astral/`) es el ejemplo en **3D**: un juego corto de islas flotantes con
modelos, cámaras, música y efectos. Ábrelo con
`cargo run -p motor-studio -- examples/faro_astral/title.dsl`, o desde los ejemplos de la lista de
proyectos, y pulsa **▶ Probar juego**. Te mueves con **WASD**, saltas con **Espacio**, usas los
interruptores con **E** y giras la cámara arrastrando con el botón derecho.

## Guardar y cargar partida

Puedes guardar el avance del jugador (en qué escena está, dónde está cada cosa, cuántas
monedas tiene, cuánta vida le queda y qué ya recogió) para continuar después, por ejemplo
al tocar una hoguera o al caerse.

- **Acciones en las reglas:** en el editor de reglas elige **guardar la partida** o
  **cargar la partida**. El campo **ranura** es opcional: si lo dejas vacío usa la ranura
  `1`; puedes poner otro nombre (como `2` o `auto`) para tener varios guardados.
- **Guardado automático:** en **Escenas del juego**, marca **Guardar la partida al cambiar
  de escena** para guardar automáticamente en la ranura `auto` cada vez que el juego entre
  en otra escena. El ajuste se guarda al instante en `proyecto.orbit` y se puede recuperar
  con una regla que haga **cargar la partida** de la ranura `auto`.
- **Probar en Studio:** **▶ Play** y **▶ Probar juego** guardan y cargan partidas de verdad,
  y la barra de estado te avisa de lo que pasa ("Partida guardada (ranura 1)", "Partida
  cargada (ranura 1, escena nivel2)"). Guarda la escena antes de poder guardar partidas; si
  tienes cambios sin guardar, las partidas usan la versión guardada en disco y Studio te
  avisa. **⟲ Reset** vuelve a la escena que estabas editando y **no** borra tus partidas.
- **Borrar partidas:** al final de **Escenas del juego** ves qué ranuras hay guardadas
  ("Partidas guardadas: 1, auto") y el botón **Borrar partidas guardadas** para limpiarlas
  y probar tu juego desde cero.
- **Dónde quedan las partidas:** se guardan fuera de la carpeta del juego, en tu carpeta de
  datos de usuario, así no se mezclan con tus escenas:
  - **Linux:** `~/.local/share/OrbitEngine/games/<tu_juego>/saves/`
  - **macOS:** `~/Library/Application Support/OrbitEngine/games/<tu_juego>/saves/`
  - **Windows:** `%APPDATA%\OrbitEngine\games\<tu_juego>\saves\`

Hay un ejemplo en `examples/guardado/`: una hoguera que guarda al tocarla, un hueco que
carga el último guardado si te caes, y una segunda escena con guardado automático.

## Elementos compartidos

Los elementos de un juego (el héroe, la moneda, los pinchos) se pueden definir **una sola vez**
para todas sus escenas. Así, si cambias el color de la moneda, cambia en todos los niveles.

- En la pestaña **Elementos**, elige un elemento y pulsa **Compartir con todas las escenas**.
  Desde entonces dice **Compartido con todas las escenas del juego**, y en la lista aparece
  "· compartido". Al guardar, Studio lo escribe en `elementos.dsl`, junto a la escena (`elements.dsl` si el juego
  ya lo tiene, o si lo creas con Studio en inglés).
- En otra escena del juego que todavía no los usa, pulsa **Usar los elementos compartidos del
  juego** (arriba de la lista de Elementos). Si esa escena tenía un elemento con el mismo
  nombre, toma la forma del compartido; cada copia conserva sus propios ajustes.
- Las escenas nuevas que crees con **Nueva escena…** ya usan los elementos compartidos.
- Cada copia puede seguir siendo distinta: por ejemplo, la moneda del ejemplo es un círculo en
  el nivel 2D y una caja en el nivel 3D.
- No puedes borrar un elemento compartido mientras otra escena tenga copias: Studio te dice
  cuáles son para que las borres allí primero.
- Si una escena tiene un elemento propio con el nombre de uno compartido, Studio no la guarda
  y te pide que lo compartas (reemplaza al compartido) o le cambies el nombre.

Compartir es un cambio de la escena como cualquier otro: **Deshacer** lo revierte antes de
guardar. Por ahora un elemento compartido no se puede volver a hacer propio de una escena; si
quieres una versión distinta, crea otro elemento.

## Abrir y guardar

- **📂 Abrir…** abre otra escena. Escribe la ruta del archivo `.dsl` o pulsa **Buscar…** para
  elegirlo en una ventana de archivos. Si la escena actual tiene cambios sin guardar, Studio
  te avisa y el botón dice **Abrir sin guardar**: pulsa *Cancelar*, guarda, y vuelve a abrir
  si no quieres perderlos. Si el archivo no se puede leer, la escena actual queda como estaba.
- También puedes hacer doble clic en un archivo `.dsl` si tu sistema lo asocia con Studio,
  o pasar la ruta al abrir Studio desde la terminal (`motor-studio mi-escena.dsl`).
- **💾 Guardar** o **Ctrl+S** escribe la escena en su archivo `.dsl`. Si la escena no tiene
  archivo todavía, Studio te pide una ruta (por ejemplo `niveles/nivel1.dsl`).
- Un **\*** en el botón (`Guardar*`) significa que hay cambios sin guardar.
- Si guardas mientras juegas, se guarda la escena de antes de Play, no las posiciones del
  juego en curso.
- Si cierras la ventana con cambios sin guardar, Studio pregunta antes: *Guardar y salir*,
  *Salir sin guardar* o *Cancelar*.

### Cuando otro cambia el archivo

Un agente de IA (o tú, con un editor de texto) puede modificar el archivo `.dsl` mientras
Studio está abierto:

- Si no tienes cambios sin guardar, Studio **recarga la escena sola**.
- Si los tienes, aparece un aviso amarillo: **Recargar** (descarta tus cambios y carga los
  del archivo) o **Mantener mis cambios** (ignora esta versión del archivo; la próxima vez
  que guardes, se sobrescribe).

Recargar borra el historial de deshacer, porque la escena del archivo pasa a ser el nuevo
punto de partida.

## Exportar el juego

**📦 Exportar juego…**, en la barra de arriba, crea un archivo que cualquiera puede abrir y jugar sin
tener Orbit Engine, ni internet, ni una cuenta.

1. Escribe el **Nombre** del juego y, si quieres, elige un **Icono** (una imagen PNG, mejor cuadrada).
2. Elige el **Sistema** de quien va a jugar: Windows, macOS o Linux. Puedes exportar para los tres desde
   cualquiera de ellos; expórtalo una vez para cada uno.
3. Elige la **Carpeta**. Studio propone `Juegos exportados`, dentro de tu carpeta **Orbit Engine**.
4. Pulsa **Exportar**. Si hay cambios sin guardar, el botón dice **Guardar y exportar**.

El resultado es un `.zip`, por ejemplo `Mi juego-Windows.zip`: envía ese archivo. Si exportas para tu
propio sistema, al lado queda también el juego descomprimido y puedes pulsar **Probar el juego**.

- **Qué lleva:** todas las escenas de tu juego y solo las imágenes, modelos y sonidos que usan. **Nunca** lleva
  tus claves, tus notas para la IA, tus ideas ni las rutas de tu computadora.
- **Se juega como en Play:** mismas reglas, mismos controles y mando, misma música y sonidos. **Esc** abre la pausa (continuar,
  pantalla completa, empezar de nuevo y salir) y **F11** cambia a pantalla completa.
- **Partidas guardadas:** quedan en la computadora de quien juega. Si exportas una versión nueva del
  mismo juego, con el mismo nombre, las encuentra. Para eso Studio guarda `exportar.orbit` junto a tus
  escenas: no lo borres.
- **Si ya lo exportaste ahí**, Studio pregunta antes de reemplazarlo. Nunca toca archivos que no hizo él.
- **La primera vez que se abre**, Windows y macOS avisan de que no conocen el juego, porque no está
  firmado. El `.zip` trae un archivo `LEEME` que explica qué pulsar. En Windows con el *Control
  inteligente de aplicaciones* activado, no se puede abrir.
- En Linux el icono se ve en la ventana del juego, pero no en el archivo.

Si falta una imagen, un sonido o una escena, Studio dice cuál y dónde se usa, y no exporta un juego roto.

## Elementos e imágenes

Un **elemento** es un tipo de cosa de tu juego: el héroe, un murciélago, una moneda. Lo
defines una vez (forma, imagen, comportamiento, etiquetas) y después pones en la escena
todas las **copias** que quieras. Si cambias el elemento, cambian todas sus copias.

Para ver un ejemplo armado:

```bash
cargo run -p motor-studio -- examples/sprites/escena.dsl
```

### 1. Traer tus imágenes

Las imágenes viven en la carpeta **`assets/`**, al lado del archivo de la escena (para
`niveles/nivel1.dsl` es `niveles/assets/`). Por eso, **guarda la escena primero**: hasta
entonces Studio no sabe dónde está esa carpeta.

En la pestaña **Elementos**, abajo a la izquierda está la lista **Archivos (assets/)**:

- **Importar…** abre el selector de archivos y copia los PNG que elijas a `assets/`.
- **📂 Carpeta** abre `assets/` en el explorador de archivos: también puedes copiar los PNG
  ahí a mano. Studio los ve solo, en un segundo.
- En Windows, macOS y Linux con X11 también puedes **soltar archivos PNG sobre la
  ventana**. (En Linux con Wayland eso todavía no funciona; usa Importar….)

Las imágenes tienen que ser **PNG**. Si el nombre tiene espacios o símbolos, Studio lo
cambia por uno que el motor acepta (`Héroe Final (1).PNG` → `Héroe_Final__1_.png`). Si ya
hay un archivo con ese nombre y es otra imagen, la nueva se guarda como `nombre-2.png`.
Importar es lo único que no se deshace con Ctrl+Z: si te equivocas, borra el archivo de la
carpeta.

**Animaciones:** una animación es una tira de cuadros del mismo ancho, uno al lado del
otro (una *sprite sheet* horizontal). Por ejemplo, una imagen de 64×16 son 4 cuadros de
16×16.

### 2. Crear un elemento

Hay dos caminos:

- Junto a una imagen de la lista, pulsa **Crear elemento**. Studio crea un elemento con
  esa imagen y, si es una tira, adivina cuántos cuadros tiene.
- Escribe un nombre en el campo de arriba y pulsa **+ Nuevo** para empezar desde cero.

Al elegir un elemento de la lista, a la derecha ves su vista previa (animada) y lo puedes
cambiar:

- **Imagen:** qué PNG usa, cuántos **cuadros** tiene y a qué **velocidad** se animan
  (cuadros por segundo). *(ninguna)* quita la imagen.
- **Tamaño:** cuánto ocupa en el juego. La imagen se estira para llenarlo, así que dale la
  misma proporción que un cuadro (cuadros de 16×16 → tamaño 1×1).
- **Color (si no hay imagen):** el color con el que se dibuja si no tiene imagen o si la
  imagen falta.
- **Comportamiento** y **Etiquetas:** igual que en la pestaña Escena.

El número **×N** de la lista dice cuántas copias hay en la escena.

### 3. Colocar copias

- En **Elementos**, pulsa **Colocar en la escena**: agrega una copia donde mira la cámara
  y te lleva a la pestaña Escena con la copia elegida.
- En **Escena**, el menú **➕ Añadir** muestra tus elementos en **Elementos del juego**.

Una copia tiene su propia posición, rotación y patrulla. En la lista de la escena se ve
así: `🎮  p1 · heroe` (la copia `p1` del elemento `heroe`).

### 4. Copias distintas del original

Al elegir una copia, el inspector muestra arriba **Copia de «heroe»** y dos botones:

- **Ver elemento** te lleva al elemento en la pestaña Elementos.
- **Igual que el elemento** borra las diferencias de esa copia (no toca su posición).

Si cambias algo en el inspector de una copia (el color, el tamaño, una etiqueta…), solo
cambia esa copia: es una **diferencia**. Cuando después cambies el elemento, la copia
recibe todo lo nuevo pero conserva sus diferencias.

**🗑 Borrar elemento** (en la pestaña Elementos) pregunta antes. Las copias no desaparecen:
quedan en la escena como entidades sueltas, con el mismo aspecto. Se puede deshacer.

### Fondos, mosaicos y profundidad

Tres opciones de imagen sirven para que un juego 2D se vea profesional. Se escriben en la
escena (o se las pides al asistente), por ejemplo `img(pasto.png tile=2)`:

- **`tile`**: la imagen se **repite** en vez de estirarse. Con `tile=2` cada copia mide 2
  de ancho; así un suelo largo es una sola entidad.
- **`parallax`**: capas de fondo que se mueven **más lento** que el nivel al avanzar
  (montañas a `0.15`, bosque a `0.6`). Con `0` la imagen queda quieta en la pantalla, como
  un cielo.
- **Profundidad**: la tercera coordenada de `at(x,y,z)` decide qué se dibuja delante. Los
  fondos van con `z` negativa (`-8`), la decoración un poco detrás (`-1`) y lo que quieras
  delante del jugador con `z` positiva.

El héroe anima solo mientras camina: el primer cuadro es quieto, el último en el aire y los
del medio el paso. Al recibir daño parpadea mientras es invulnerable.

### 5. Si falta una imagen

Si borras o renombras un PNG que la escena usa, nada se rompe: esas entidades se dibujan
con su figura y su color, y la barra de estado avisa **⚠ Falta assets/heroe.png**. Si
editas un PNG con otro programa, Studio lo recarga solo.

### 6. Guardar en git

La escena (con sus elementos) es texto y las imágenes están en `assets/`: sube las dos
cosas a git. El `.gitignore` de Orbit Engine ignora los PNG sueltos (capturas), pero **no**
los que están dentro de una carpeta `assets/`.

### 7. Modelos 3D

Además de imágenes, una entidad puede verse como un **modelo 3D** (`.glb`). El modelo es
solo el aspecto: el **cuerpo** sigue siendo su figura (caja, esfera…), y con él choca, se
apoya o toca la meta.

- **Traer tus modelos:** igual que las imágenes. **Importar…** acepta archivos `.glb`, y
  también puedes copiarlos en `assets/` o soltarlos sobre la ventana. Exporta desde Blender
  (u otro programa) como *glTF binario (.glb)*.
- **Crear un elemento:** junto a un modelo de la lista, pulsa **Crear elemento**. Studio usa
  las medidas del modelo para el tamaño del cuerpo.
- **Elegir el modelo:** en el inspector (de la Escena o de un elemento), **Modelo 3D** dice
  qué modelo se ve y cómo se acomoda:
  - **Dentro del cuerpo:** se agranda o achica sin deformarse hasta caber en el cuerpo.
  - **Estirado al cuerpo:** se estira para llenarlo justo.
  - **Tamaño original:** las medidas del modelo, en metros.
- **Ajustar el cuerpo al modelo** (en el inspector de la Escena) le da al cuerpo las
  proporciones del modelo, sin cambiar su altura.
- **Que lo haga la IA:** si no tienes un modelo, pídeselo al asistente (*«hazme una casa
  de madera»*). Lo arma con **Sculta** y lo guarda en `assets/`. La pestaña **Agentes** dice
  si Sculta está instalado; si no lo está, la IA arma los objetos con figuras.

Si un modelo falta o está roto, la entidad se dibuja con su imagen o su color, como con las
imágenes. Los `.glb` dentro de `assets/` se suben a git junto con la escena.

## Sonido y música

Los sonidos viven en `assets/`, como las imágenes.

- **Traer sonidos:** **Importar…** acepta archivos `.ogg` (Vorbis) y `.wav`; también puedes soltarlos
  sobre la ventana, o copiarlos en `assets/` si su nombre no tiene espacios ni paréntesis. Si Studio dice que uno no se puede usar, guárdalo en tu
  programa de audio como `.wav` o como `.ogg` (Vorbis). Los `.mp3` no se aceptan.
- **Escuchar:** pulsa **▶** junto a un sonido de la lista **Archivos (assets/)** o de la escena. Para
  pararlo, pulsa **⏸** ahí o en la barra de abajo. Escuchar no cambia tu escena.
- **Poner música:** en la pestaña **Escena**, debajo de Controles, está **Música**. Elige un archivo y su
  volumen. La música se repite mientras estás en esa escena. Si la escena siguiente tiene la misma,
  sigue sin cortarse; si tiene otra, cambia. *(ninguno)* la quita.

- **Sonidos de una entidad:** en el inspector (de la Escena o de un elemento), **Sonidos** muestra lo
  que suena solo, sin reglas: **Al saltar** si la controla el jugador y tiene gravedad, **Al caer al suelo** si tiene
  gravedad y **Al perder vida** si tiene vida. El volumen es el mismo para todos. En una copia es un
  ajuste propio: **Igual que el elemento** lo quita, junto con los demás de esa copia.
- **Lo demás, con reglas:** la acción **reproducir un sonido** hace sonar un archivo una vez, con su
  volumen. Por ejemplo: cuando el héroe toca una moneda, destruir la moneda y reproducir `moneda.wav`.

Para una música larga usa `.ogg`: ocupa mucho menos. Si un sonido falta, el juego sigue en silencio y
la barra de estado avisa al dar a Play.

## Asistente de IA

Puedes pedirle cambios a una IA sin salir de Studio: "agrega tres monedas arriba de la
plataforma", "haz que el murciélago patrulle", "¿se puede ganar este nivel?". La IA **solo
puede tocar tu juego**: la escena abierta, sus elementos, sus imágenes (verlas, no crearlas),
probar el nivel y mirar la vista. No puede abrir ni guardar archivos, ni usar tu computadora.
**Guardar siempre lo haces tú.**

### Usar tu cuenta, sin claves

Si ya pagas un plan de Claude o de ChatGPT, puedes usarlo en Studio sin copiar ninguna clave.
Studio trabaja con el programa oficial de cada uno, instalado en tu computadora:

| Cuenta | Programa |
| --- | --- |
| Claude | **Claude Code**, de Anthropic |
| ChatGPT | **Codex**, de OpenAI (en prueba) |

Abre la pestaña **Agentes**. En **Usa tu cuenta**, cada programa te dice cómo está y qué falta:

| Qué ves | Qué hacer |
| --- | --- |
| "… no está instalado en esta computadora." | Copia la línea que aparece, pégala en una terminal y pulsa **Revisar otra vez**. Studio no instala nada por su cuenta. |
| "Está instalado. Solo falta que inicies sesión…" | Pulsa **Iniciar sesión**: se abre la página del fabricante en tu navegador. Termina ahí y vuelve a Studio. |
| "Listo" | Pulsa **Usar …**. Ya puedes abrir el **Asistente**. |
| "Tu sesión terminó." | Pulsa **Iniciar sesión otra vez**. |
| "Tu versión de … es muy antigua para Studio." | Copia la línea que aparece, pégala en una terminal y pulsa **Revisar otra vez**. |

Lo que pidas cuenta para los límites de tu plan. Si tu programa usa una clave o un
servicio de tu empresa, se cobra ahí, y Studio te lo avisa. Si esa clave está en los ajustes de
Claude Code, Studio no la carga: inicia sesión con tu cuenta o agrega la clave en **Otras formas**.

Studio nunca ve tu contraseña ni tu sesión: las guarda el programa. **Dejar de usarlo** lo quita
del asistente, pero no cierra tu sesión en el programa.

Mientras trabaja para Studio, el programa **solo recibe las herramientas de Orbit Engine**: no
puede usar la terminal, tus archivos ni internet, y no carga tus otros ajustes, complementos ni
servidores MCP.

### Conectar una IA con una clave o un modelo local

Studio usa **tu propia cuenta** del servicio que elijas. El servicio cobra el uso según sus
precios (Studio no cobra nada aparte); los modelos que corren en tu computadora no tienen
costo.

1. Abre la pestaña **Agentes** y, en **Otras formas**, pulsa **Agregar conexión**.
2. Elige el **servicio**:

   | Servicio | Qué necesitas |
   | --- | --- |
   | Claude (Anthropic) | Una clave: pulsa **Conseguir clave**. |
   | ChatGPT (OpenAI) | Una clave: pulsa **Conseguir clave**. |
   | Gemini (Google) | Una clave: pulsa **Conseguir clave**. |
   | OpenRouter | Una clave: pulsa **Conseguir clave**. |
   | Ollama (en tu computadora) | Tener Ollama abierto, con un modelo descargado. |
   | LM Studio (en tu computadora) | Tener LM Studio abierto, con su servidor encendido. |
   | Otro compatible con OpenAI | La dirección del servicio y, si la pide, su clave. |

3. Pega la clave (se oculta al escribirla) y pulsa **Probar y guardar**.
4. Si funciona, elige el **modelo** de la lista (tiene buscador) y pulsa **Listo**. Si el
   servicio no da la lista, escribe el nombre del modelo y pulsa **Guardar conexión**.

La casilla **Esta IA puede ver imágenes** permite enviarle capturas de la vista.

En la misma pestaña puedes **Probar**, **Editar** o **Quitar** cada conexión. Al quitarla se
borra su clave.

**Tu clave** se guarda en el llavero de tu sistema (Llavero en macOS, Administrador de
credenciales en Windows, el llavero del escritorio en Linux). No se escribe en tus archivos
ni se vuelve a mostrar. Si tu sistema no tiene llavero, Studio te avisa y la clave dura solo
mientras esté abierto.

### Qué se envía

La IA recibe tus mensajes y lo que necesita de tu juego: el texto de la escena, tus notas e ideas,
los nombres y la carpeta de tus imágenes y modelos, los resultados de las pruebas y las capturas de
la vista (solo si la IA puede ver imágenes). Adónde llegan depende de la conexión:

- **Con tu propia cuenta**: a Anthropic (Claude Code), a OpenAI (Codex) o al servicio de empresa que
  tenga configurado tu programa. El programa también envía a su fabricante sus datos habituales, como
  los de tu cuenta. Claude Code guarda en tu computadora sus conversaciones, también las que tiene
  con Studio.
- **Con una clave u otro servicio**: al servicio que elijas, junto con tu clave si la tiene.
- **Con un modelo que corre en tu computadora** (Ollama o LM Studio): no sale nada de ella. Ollama
  también ofrece modelos que corren en la nube: con esos, lo que envías sí sale a internet.

### Pedir cambios

1. En la barra de arriba pulsa **Asistente**: el panel aparece a la derecha de la escena.
2. Arriba del panel elige la **IA** y el **Modelo**.
3. Escribe tu pedido y pulsa **Enviar** (o **Enter**). **Shift+Enter** hace un salto de línea.

Mientras la IA trabaja ves la escena cambiar en vivo y una línea por cada cosa que hace
("Leyó la escena", "Agregó moneda2"). Hasta que termine no puedes editar a mano, deshacer,
jugar ni abrir otra escena; **Guardar** sí funciona.

- **Detener** la frena en el acto. Lo que ya cambió queda.
- **Deshacer estos cambios** quita todo lo que hizo esa respuesta de una vez. Si después
  hiciste otros cambios, usa **Ctrl+Z** para volver atrás paso a paso.
- **Nueva conversación** borra el chat (la escena no cambia). Cambiar de IA o de modelo,
  abrir otra escena o recargarla desde el disco también empieza una conversación nueva.
- Si estás jugando, pulsa **⟲ Reset** antes de pedir cambios.

### Notas para la IA

- **📌 Nota para la IA** (en el inspector): escribe qué quieres cambiar de esa entidad y
  pulsa *Guardar nota*. Funciona también durante el juego, que es cuando se notan los
  problemas.
- **Ideas → Exportar Intención (IR):** guarda el tablero en un formato que la IA lee.

Las dos se guardan junto al archivo de escena (`pin_feedback.json` e `intent.ir.txt`). El
asistente las lee cuando se lo pides ("lee mis notas"), y no las borra.

### Si algo falla

| Qué dice Studio | Qué hacer |
| --- | --- |
| "La clave no funciona. Revísala en Agentes." | Copia la clave de nuevo en **Agentes → Editar**. |
| "Tu cuenta de … no tiene saldo." | Recarga saldo en la página del servicio. |
| "… está muy ocupado. Prueba en un rato." | Studio ya reintentó solo; espera unos minutos. |
| "No hay conexión con …" | Revisa internet; en modelos locales, abre Ollama o LM Studio. |
| "Ese modelo no está disponible para tu clave." | Elige otro modelo. |
| "Ese modelo no puede editar la escena." | Elige otro modelo: ese no sabe usar herramientas. |
| "La conversación es muy larga." | Pulsa **Nueva conversación**. |
| "Llegaste al límite de tu plan…" | Espera el tiempo que indica, o elige otra IA. |
| "Tu sesión de … terminó…" | Pulsa **Abrir Agentes** e inicia sesión otra vez. |
| "… no está instalado…" o "Tu versión de … es muy antigua…" | Pulsa **Abrir Agentes** y sigue el paso que muestra. |
| "… se cerró antes de terminar." | Pídelo otra vez. Lo que ya cambió queda, y puedes deshacerlo. |
| "La IA no quiso hacer esto." | Pídelo de otra forma. |
| "Hice muchos pasos seguidos y paré…" | Revisa lo hecho y dile que siga. |

Ante cualquier otro error, **Copiar detalles** copia la información técnica (sin tu clave)
para soporte.

### Agentes externos (para programadores)

También puedes usar un agente fuera de Studio por MCP (ver el [README](../README.md)):
trabaja sobre el archivo `.dsl` y Studio lo recarga solo.

## Atajos

| Atajo | Acción |
| --- | --- |
| Ctrl+Z | Deshacer |
| Ctrl+Shift+Z / Ctrl+Y | Rehacer |
| Ctrl+S | Guardar |
| WASD / flechas | Mover al jugador (en Play) |
| Espacio | Saltar (en Play) |
| E | Interactuar con lo que tienes cerca (en Play) |
| Mando | Jugar con palanca o cruceta y A para saltar (en Play) |
| Arrastrar en la vista | Girar la cámara (3D) o desplazarla (2D) |
| Rueda del ratón | Acercar / alejar |

Los atajos no actúan mientras escribes en un campo de texto.

## Próximamente

- **Tablero de ideas** para equipos: kanban y pizarra guardados en el proyecto.
- **Tutorial interactivo** paso a paso dentro de Studio.
