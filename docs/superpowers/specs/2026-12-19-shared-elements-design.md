# F4b — Elementos compartidos entre escenas (`use elementos.dsl`)

Fecha: 2026-12-19. Sigue a F4 (varias escenas). Hoja de ruta: sección F4, "Reglas".

## Por qué

Con F4 un juego tiene varias escenas, pero cada escena define sus propios elementos: la
moneda del nivel 1 y la del nivel 2 son dos `def` distintos. Si cambias su color tienes que
hacerlo en cada nivel. Con F4b defines la moneda una vez y la usan todos los niveles; el
catálogo de Elementos pasa a ser del juego y no de cada escena. Sirve igual para cualquier
tipo de juego (plataformas, vista desde arriba, puzles), y para agentes cuesta casi lo mismo
en tokens que hoy.

## Objetivos

- Una escena puede decir `use elementos.dsl`: un archivo junto a la escena que solo tiene
  líneas `def`. Sus elementos se usan en la escena como si estuvieran definidos en ella
  (copias, reglas `:moneda`, diferencias por copia).
- Al guardar se escriben los dos archivos: la escena (sin los elementos compartidos) y la
  biblioteca.
- Studio: en Elementos, **Compartir con todas las escenas** y la marca "compartido"; un botón
  para empezar a usar los elementos compartidos del juego en una escena que todavía no los
  usa; las escenas nuevas de un juego con biblioteca ya los usan.
- Agentes: `share <nombre>` en `apply_patch`; `get_dsl_slice` muestra qué elementos son
  compartidos.

## No objetivos

- Dejar de compartir un elemento (volverlo local de una escena). Si quieres una versión
  distinta, crea otro elemento. (Con deshacer se puede volver atrás antes de guardar.)
- Varias bibliotecas por escena o bibliotecas en subcarpetas.
- Que un agente cargue la biblioteca en una escena que no la usa (en Studio sí, con el botón).
  `share` desde un agente en esa escena funciona y no borra lo que ya hay en el archivo.

## Antiobjetivos

- Perder elementos de la biblioteca al guardar una escena que no los conoce.
- Que una escena sin `use` cambie en algo: todo sigue igual que hoy.

## Enfoques considerados

1. **`use` explícito en cada escena (elegido).** Lo pide la hoja de ruta; la escena dice de
   dónde vienen sus elementos, así que se entiende al leerla y sigue abriéndose sola.
2. **Biblioteca implícita**: todo `elementos.dsl` junto a `proyecto.orbit` entra en todas las
   escenas. Menos pasos, pero una escena copiada a otra carpeta cambia sin que nada lo diga, y
   escenas sueltas sin proyecto quedan fuera.
3. **Elementos dentro de `proyecto.orbit`.** Mezcla dos cosas en un archivo que hoy es corto y
   ata la biblioteca al proyecto (F4 deja las escenas sueltas funcionando sin proyecto).

## Diseño

### Lenguaje

- Escena: `use <archivo>.dsl` (un nombre con letras, números, `_` y `-`, terminado en `.dsl`),
  como mucho una vez, antes de las copias que usen sus elementos. Forma canónica: justo
  después de `scene`.
- Biblioteca: solo líneas `def` y comentarios `#`. Otra palabra da error con el nombre del
  archivo y la línea.
- Un `def` local con el mismo nombre que uno de la biblioteca es un error ("element 'moneda'
  is already in elementos.dsl").
- Sin carpeta (texto suelto, `parse_dsl`), `use` da error claro: "use needs the scene's
  folder". `parse_dsl_with(text, resolver)` lee la biblioteca con el resolvedor.
- Si falta el archivo de la biblioteca, la escena no se abre y el error lo dice.

### Mundo

- `ElementDef.shared: bool` (serde default). `World.library: Option<Library>` con
  `file: String` y `removed: Vec<String>` (elementos compartidos borrados en esta sesión; no
  va al DSL).
- Orden: los compartidos primero (en el orden del archivo), luego los locales. `share` mueve el
  elemento al final del bloque de compartidos, para que guardar y volver a abrir dé el mismo
  mundo.

### Parches

- `share <nombre>`: el elemento pasa a la biblioteca. Si la escena no tenía, usa
  `elementos.dsl`. Error si no existe el elemento; no hace nada si ya era compartido.
- `def <nombre> …` sobre un compartido lo reemplaza y sigue compartido.
- `d :<nombre>` sobre un compartido lo borra y lo anota en `removed`.

### Texto

- `serialize_dsl` (archivo de escena): `use x.dsl` después de `scene`, sin los `def`
  compartidos. `serialize_library(world)` da el archivo de la biblioteca.
- Vista para agentes (`serialize_dsl_filtered`, `get_dsl_slice`): igual que hoy, con todos los
  `def`, y la línea `use elementos.dsl moneda pinchos` que nombra los compartidos. El
  analizador acepta esos nombres y comprueba que estén en la biblioteca.

### Archivos

- `read_scene_file(path)`: lee la escena y su biblioteca de la misma carpeta.
- `write_scene_file(path, world)`: escribe la escena y, si hay biblioteca, el archivo de la
  biblioteca: los compartidos del mundo, más los `def` que ya estaban en el archivo y que el
  mundo no tiene ni borró (así otra escena no pierde los suyos). Si el mundo tiene uno con el
  mismo nombre, gana el del mundo.
- `DirSource::load` y `MemSource` (busca la biblioteca entre sus textos) resuelven `use`;
  `check_project` informa una escena rota por biblioteca como ya hace con cualquier error.
- CLI `run`, MCP `load_scene` / `save_scene` y Studio abrir/guardar usan estas funciones.

### Studio

- Inspector de Elementos: si es compartido, "Compartido con todas las escenas del juego". Si
  no, botón **Compartir con todas las escenas** (un paso de deshacer).
- Si la escena no usa biblioteca y en su carpeta hay `elementos.dsl`: botón **Usar los
  elementos compartidos del juego (N)**. Aplica un parche con los `def` del archivo y sus
  `share`. Un elemento local con el mismo nombre toma la forma del compartido.
- Borrar un elemento compartido que usan otras escenas de la carpeta: no se permite; el
  mensaje dice qué escenas lo usan y que borres allí sus copias primero.
- **Nueva escena…** en un juego con biblioteca crea la escena con `use elementos.dsl`.
- Ayuda y `docs/studio.md`: sección "Elementos compartidos".

### Agentes

- `apply_patch`: la descripción suma `share <name> (element used by every scene of the game)`.
- `get_dsl_slice` muestra la línea `use … nombres`.

## Ejemplo

`examples/proyecto/elementos.dsl` con la moneda. El nivel 1 (2D) la usa tal cual; el nivel 2
(3D) la usa con su propia forma (`@box(...)` como diferencia de la copia). Los dos niveles
siguen ganándose con la CLI.

## Aceptación

- Test: guardar y volver a abrir una escena con biblioteca da el mismo mundo; la biblioteca
  conserva los elementos de otra escena al guardar.
- Test: una partida por las tres escenas del ejemplo sigue ganándose con la biblioteca.
- Test: `share` y el borrado de compartidos con deshacer en Studio.

## Lo que queda al constructor

Textos exactos de mensajes, dónde va cada botón en el inspector, nombres internos.
