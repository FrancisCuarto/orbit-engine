# Guía de Orbit Engine Studio

Orbit Engine Studio es la aplicación de escritorio para crear y probar juegos con Orbit Engine.
Puedes armar una escena con el ratón, probarla al instante y dejar notas para que un
agente de IA haga los cambios por ti. No hace falta saber programar.

```bash
cargo run -p motor-studio -- examples/minigame.dsl
```

Si no indicas un archivo, Studio abre `scene.dsl` de la carpeta actual o, si no existe,
una escena de demostración.

## Las pestañas

| Pestaña | Para qué sirve |
| --- | --- |
| **Escena** | Ver el juego, elegir entidades y editarlas. Es donde pasas la mayor parte del tiempo. |
| **Elementos** | Los personajes y objetos de tu juego (héroe, enemigos, monedas…) y sus imágenes. |
| **Ideas** | Tablero para anotar qué quieres que tenga el juego (personajes, reglas, estética). |
| **Ayuda** | Resumen de cómo se usa Studio y lista de atajos. |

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
4. **Reglas del juego** (al final del panel): decide qué pasa **al tocar la meta**, **al
   tocar un peligro** y **al caerse**: *nada*, *ganar*, *perder* o *reaparecer* (volver al
   punto de inicio).

### Deshacer

Todo cambio, hecho a mano o (pronto) por un agente, se puede deshacer:

- **↩ Deshacer** o **Ctrl+Z**.
- **↪ Rehacer** o **Ctrl+Shift+Z** / **Ctrl+Y**.

Arrastrar un número cuenta como un solo paso, aunque lo hayas movido mucho. Studio
recuerda hasta 100 pasos.

## Probar el juego

- **▶ Play** arranca el juego. Mueve al jugador con **WASD** o las **flechas** y salta con
  **Espacio**.
- **⏸ Pausa** lo detiene sin perder dónde estaba.
- **⏭ Paso** avanza un solo instante. Sirve para mirar un choque en detalle.
- **⟲ Reset** devuelve la escena **exactamente a como estaba antes de Play**, con tus
  ediciones incluidas, aunque no las hayas guardado.

Mientras juegas no se puede editar: el inspector se ve gris y dice "Pulsa ⟲ Reset para
editar". Si ganas o pierdes según las reglas, la barra superior lo muestra y el juego se
detiene hasta que hagas Reset.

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

Solo se aceptan imágenes **PNG**. Si el nombre tiene espacios o símbolos, Studio lo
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

### 5. Si falta una imagen

Si borras o renombras un PNG que la escena usa, nada se rompe: esas entidades se dibujan
con su figura y su color, y la barra de estado avisa **⚠ Falta assets/heroe.png**. Si
editas un PNG con otro programa, Studio lo recarga solo.

### 6. Guardar en git

La escena (con sus elementos) es texto y las imágenes están en `assets/`: sube las dos
cosas a git. El `.gitignore` de Orbit Engine ignora los PNG sueltos (capturas), pero **no**
los que están dentro de una carpeta `assets/`.

## Hablar con la IA

Mientras el chat con agentes llega a Studio, puedes dejarle indicaciones a un agente
conectado por MCP (ver el [README](../README.md)):

- **📌 Nota para la IA** (en el inspector): escribe qué quieres cambiar de esa entidad y
  pulsa *Guardar nota*. Funciona también durante el juego, que es cuando se notan los
  problemas.
- **Ideas → Exportar Intención (IR):** guarda el tablero en un formato que el agente lee.

Ambas cosas se guardan junto al archivo de escena (`pin_feedback.json` e `intent.ir.txt`).
El agente las lee con la herramienta `get_feedback`.

## Atajos

| Atajo | Acción |
| --- | --- |
| Ctrl+Z | Deshacer |
| Ctrl+Shift+Z / Ctrl+Y | Rehacer |
| Ctrl+S | Guardar |
| WASD / flechas | Mover al jugador (en Play) |
| Espacio | Saltar (en Play) |
| Arrastrar en la vista | Girar la cámara (3D) o desplazarla (2D) |
| Rueda del ratón | Acercar / alejar |

Los atajos no actúan mientras escribes en un campo de texto.

## Próximamente

- **Agentes:** ver qué agentes de IA hay instalados, el estado del servidor MCP, y chatear
  con el agente y modelo que elijas sin salir de Studio.
- **Tablero de ideas** para equipos: kanban y pizarra guardados en el proyecto.
- **Tutorial interactivo** paso a paso dentro de Studio.
