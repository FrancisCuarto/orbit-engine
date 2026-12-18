# Guía de AIFENGINE Studio

AIFENGINE Studio es la aplicación de escritorio para crear y probar juegos con AIFENGINE.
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
3. **Añadir entidades:** el botón **➕ Añadir** ofrece piezas listas para usar: Caja,
   Esfera, Rectángulo, Círculo, Jugador, Plataforma móvil, Meta y Peligro. La nueva entidad
   aparece donde mira la cámara y queda elegida para que la ajustes.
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

## Guardar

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
