# Guía de Orbit Engine Studio

Orbit Engine Studio es la aplicación de escritorio para crear y probar juegos con Orbit Engine.
Puedes armar una escena con el ratón, probarla al instante y pedirle cambios a una
IA para que los haga por ti. No hace falta saber programar.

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
| **Agentes** | Conectar las IA que puede usar el asistente. |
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

Todo cambio, hecho a mano o por la IA, se puede deshacer:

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

## Asistente de IA

Puedes pedirle cambios a una IA sin salir de Studio: "agrega tres monedas arriba de la
plataforma", "haz que el murciélago patrulle", "¿se puede ganar este nivel?". La IA **solo
puede tocar tu juego**: la escena abierta, sus elementos, sus imágenes (verlas, no crearlas),
probar el nivel y mirar la vista. No puede abrir ni guardar archivos, ni usar tu computadora.
**Guardar siempre lo haces tú.**

### Conectar una IA

Studio usa **tu propia cuenta** del servicio que elijas. El servicio cobra el uso según sus
precios (Studio no cobra nada aparte); los modelos que corren en tu computadora no tienen
costo.

1. Abre la pestaña **Agentes** y pulsa **Agregar conexión**.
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

Tus mensajes, el texto de la escena y las capturas de la vista van al proveedor que elijas.
Nada más sale de tu computadora. Con Ollama o LM Studio en tu computadora, no sale nada.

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
| Arrastrar en la vista | Girar la cámara (3D) o desplazarla (2D) |
| Rueda del ratón | Acercar / alejar |

Los atajos no actúan mientras escribes en un campo de texto.

## Próximamente

- **Tablero de ideas** para equipos: kanban y pizarra guardados en el proyecto.
- **Tutorial interactivo** paso a paso dentro de Studio.
