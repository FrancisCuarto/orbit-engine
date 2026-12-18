# Orbit Engine Studio: pestaña Elementos (sprites, assets y elementos reutilizables)

Fecha: 2026-12-18 · Estado: aprobado ("Si, vamos con eso") · Rama: `feature/elements`

## Intención

Que quien hace el juego defina **una sola vez** cada elemento (el héroe, un murciélago, una
moneda, una plataforma) con **su propio arte**, y después arme los niveles colocando copias.
Hoy Orbit Engine solo dibuja figuras de un color y cada entidad se describe entera en su línea;
el botón ➕ Añadir trae piezas fijas en el código.

El "para qué" (lectura de Claude, aceptada con el diseño): que el juego deje de verse como
cajas de colores y tenga el arte del equipo, y que armar un nivel sea colocar elementos ya
definidos, sin tocar el DSL.

Este trabajo pasa a ser el **proyecto 2** del roadmap; Agentes pasa a ser el 3, porque cambia
el formato de escena con el que va a trabajar el agente.

## Objetivos

- Pestaña **Elementos** en Studio: lista de elementos, inspector de elemento y archivos de
  `assets/`.
- Cargar imágenes PNG (con transparencia) y animarlas con una **hoja de sprites** (tira
  horizontal de cuadros) a una velocidad elegida.
- Elementos reutilizables: si cambia el elemento, cambian sus copias; cada copia conserva su
  posición y sus ajustes propios.
- Todo se puede deshacer (Ctrl+Z) y todo queda en texto que leen git y los agentes de IA.
- Los archivos viajan con el proyecto: carpeta `assets/` junto a la escena, subida a git.

## No-objetivos (por ahora)

- Modelos 3D, sonido, fondos con parallax, mapas de tiles.
- Estados de animación (quieto / caminar / saltar): una tira por elemento, siempre en bucle.
- Hojas de sprites con varias filas; formatos que no sean PNG.
- Renombrar elementos; compartir un mismo catálogo entre varias escenas/niveles.
- Borrar o renombrar archivos de `assets/` desde Studio (se hace con el explorador de archivos).

## Anti-objetivos (fracaso aunque "funcione")

- Que los sprites no lleguen al resto del equipo por git (hoy `.gitignore` ignora `*.png`).
- Que editar un elemento pise los ajustes propios de una copia.
- Que una imagen faltante o rota rompa la escena (debe verse la figura de color y un aviso).
- Que un cambio de elemento no se pueda deshacer.
- Que la IA no pueda ver ni usar los elementos (formato oculto o solo en la interfaz).

## Enfoques considerados

| Decisión | Opciones | Elegido y por qué |
| --- | --- | --- |
| Dónde viven las definiciones | **A.** Líneas `def` dentro del archivo de escena · B. Archivo de catálogo aparte (`elementos.dsl`) compartido entre niveles · C. Catálogo JSON | **A.** Hoy un proyecto es una escena; un solo archivo mantiene parches atómicos, un único deshacer y lo que lee la IA. B queda para cuando existan niveles (mover las líneas `def` a otro archivo es mecánico). C rompe el DSL compacto. |
| Cómo heredan las copias | **A.** Copia = elemento + diferencias · B. Copias sueltas (como las plantillas actuales) · C. Copias sin ajustes propios | **A.** Cumple "si cambiás el Héroe cambian todas" y "cada copia puede tener ajustes propios". B no actualiza copias; C es demasiado rígido. |
| Importar archivos | **A.** Selector de archivos nativo (crate `rfd`, usa el portal de escritorio: funciona en KDE/Wayland) + "Abrir carpeta" + arrastrar y soltar donde el sistema lo soporte · B. Solo arrastrar y soltar · C. Escribir la ruta | **A.** B no funciona en Wayland (winit 0.30 no lo implementa) y es el escritorio de quien lo pidió; C es poco amigable. |
| Dibujar sprites | **A.** El mismo pipeline con coordenadas de textura, una textura por archivo y filtrado "nearest" · B. Atlas de texturas · C. Renderer 2D aparte | **A.** Mínimo cambio; B es optimización prematura; C duplica cámara, picking y captura. |

## Diseño

### Lo que se ve

```
┌ [Escena] [Elementos] [Ideas] [Ayuda] │ ▶ Play … ──────────────────────────┐
│ Elementos               │ 🧩 heroe                       Usado 1 vez      │
│ 🎮 heroe       ×1       │ ┌──────┐ Imagen  [heroe.png ▾]                  │
│ 👾 murcielago  ×3       │ │ anim │ Cuadros [4]   Velocidad [8] cuadros/s  │
│ 🪙 moneda      ×12      │ └──────┘ Tamaño  ancho 1  alto 2                 │
│ [nombre…] [+ Nuevo]     │ Color (si no hay imagen) ■                      │
│─────────────────────────│ Comportamiento ☐ Fijo ☑ Con gravedad ☑ Sólido   │
│ Archivos (assets/)      │                ☑ Controlado por el jugador      │
│ ▣ heroe.png   64×16     │ Etiquetas  player ✕  [+]                        │
│ ▣ bat.png    128×32     │ [Colocar en la escena]   [🗑 Borrar elemento]   │
│ [Importar…] [📂 Carpeta] │                                                 │
└─────────────────────────┴─────────────────────────────────────────────────┘
```

- **Elementos (izquierda):** cada elemento con miniatura (primer cuadro de su imagen, o su
  color) y cuántas copias tiene en la escena. "+ Nuevo" crea un elemento con el nombre escrito
  (figura por defecto: `@rect(1,1)` en 2D, `@box(1,1,1)` en 3D, sólido).
- **Archivos (izquierda abajo):** los PNG de `assets/` con miniatura y tamaño en píxeles.
  Cada archivo tiene "Crear elemento" (elemento nuevo con esa imagen; ver *Adivinar cuadros*).
  "Importar…" abre el selector nativo (varios PNG a la vez) y los **copia** a `assets/`.
  "📂 Carpeta" abre `assets/` en el explorador del sistema. Soltar archivos sobre la ventana
  también importa, donde el sistema lo permite. La lista se actualiza sola si alguien agrega
  archivos a mano.
- **Inspector de elemento (derecha):** vista previa animada, imagen (combo con los archivos +
  "(ninguna)"), cuadros y velocidad, tamaño, color, comportamiento, etiquetas, "Colocar en la
  escena" (agrega una copia donde mira la cámara, cambia a la pestaña Escena y la selecciona)
  y "Borrar elemento" (pide confirmación: "Las N copias quedan en la escena como entidades
  sueltas").
- **Escena:** el menú ➕ Añadir muestra primero los elementos del juego y después las piezas
  básicas de siempre. En el inspector de una copia aparece "Copia de 🧩 murcielago"
  con [Ver elemento] y [↺ Igual que el elemento] (habilitado solo si la copia tiene ajustes
  propios). El inspector de cualquier entidad gana el campo **Imagen** (mismo widget).
  En la lista de entidades, las copias muestran el nombre de su elemento en gris.
- Si la escena no tiene archivo todavía, Importar dice "Guarda la escena primero" y abre
  "Guardar como".
- Si falta una imagen o no se puede leer, la entidad se dibuja con su figura y color, y la
  barra de estado muestra "⚠ Falta assets/heroe.png".

### Formato (DSL)

```
scene cueva mode=2d
def heroe @rect(1,2) img(heroe.png frames=4 fps=8) +dyn +col +ctrl_basic +player
def murcielago @rect(1,0.6) img(bat.png frames=2) +hazard
def moneda @circle(0.3) col(#ffd166) +goal
e p1 :heroe at(0,1)
e bat1 :murcielago at(4,3) +patrol(4,3,0..8,3,0 v=2)
e bat2 :murcielago at(9,3) col(#ff0000) -hazard
on goal -> win
```

- `def <nombre> <figura> [col(#hex)] [img(...)] [+static +dyn +col +ctrl_basic +etiqueta…]`
  crea o **reemplaza** un elemento. La figura es obligatoria. `at`, `rot` y `+patrol` no van
  en `def` (son de cada copia) y dan error explicativo.
- `e <id> :<nombre> [ajustes…]` crea una copia: parte del elemento y aplica los ajustes.
  Con `:<nombre>` la figura es opcional. En líneas `e` se aceptan también `-dyn`, `-col`,
  `-static`, `-ctrl_basic`, `-img` y `-<etiqueta>` (para quitar algo que trae el elemento).
- `img(<archivo> [frames=N] [fps=F])`: ruta relativa a `assets/`, solo `.png`, sin espacios,
  sin `..`, sin ruta absoluta. `frames` ≥ 1 (por defecto 1), `fps` > 0 (por defecto 8).
- Parches nuevos: `p <id> img(...)`, `p <id> -img`, `p <id> :<nombre>` (vincula la entidad al
  elemento y la deja **igual que el elemento**: figura, color, imagen, comportamiento y
  etiquetas; conserva posición, rotación y patrulla), `d :<nombre>` (borra el elemento; sus
  copias quedan como entidades sueltas con su aspecto actual).
- Orden al guardar: `scene`, `def`, `e`, `on`. Al leer, un `def` debe aparecer antes de las
  copias que lo usan ("unknown element 'x'").
- `get_dsl_slice` con filtro incluye solo los `def` que usan las entidades filtradas; el filtro
  también coincide con el nombre del elemento (filtrar `murcielago` trae todas sus copias).
- Nombres de elemento: no vacíos, sin espacios ni paréntesis, sin empezar con `+ - @ # :`
  (se permiten tildes y ñ). Elementos e ids de entidades son espacios de nombres separados.
- `def` no acepta tokens `-x` (no hay nada que quitar).

### Reglas de herencia (copia = elemento + diferencias)

- Campos que da el elemento: figura, color, imagen (archivo, cuadros, velocidad), Fijo,
  Con gravedad, Sólido, Controlado por el jugador, etiquetas. Todo lo demás (id, posición,
  rotación, patrulla, estado de la física) es siempre de la copia.
- Una copia **tiene un ajuste propio** en un campo cuando su valor difiere del elemento
  (comparando el texto DSL, así el redondeo a 4 decimales y a `#rrggbb` no inventa
  diferencias). Etiquetas: se compara etiqueta por etiqueta (agregadas `+t`, quitadas `-t`).
- Al guardar, una copia escribe solo `:<nombre>`, su posición/rotación/patrulla y sus ajustes.
- Al reemplazar un elemento (`def` con un nombre existente): para cada copia se calculan sus
  ajustes contra el elemento **viejo** y se aplican sobre el **nuevo**. Los campos sin
  ajuste siguen al elemento; los ajustados se conservan.
- Un ajuste igual al valor del elemento deja de ser ajuste (es indistinguible y es lo
  esperado: "↺ Igual que el elemento" funciona así).

### Imágenes en el motor

- Carpeta: `assets/` junto al archivo de escena (`motor_core::feedback::assets_dir`, misma
  convención que `pin_feedback.json`). Sin archivo de escena, el MCP usa `./assets`; Studio
  pide guardar primero.
- Una entidad con imagen se dibuja como un **rectángulo con textura** del tamaño de su figura
  en X/Y (`@rect(w,h)` → w×h; `@circle(r)`/`@sphere(r)` → 2r×2r; `@box(x,y,z)` → x×y).
  En 3D es una "carta" plana mirando hacia +Z. La colisión sigue usando la figura.
- Los sprites no se iluminan (se ven con sus colores también en 3D). `col` se ignora mientras
  la imagen cargue bien; si falla, se usa la figura con `col`.
- Transparencia: los píxeles con alfa < 0.5 se descartan (sin problemas de orden de dibujo).
  Filtrado "nearest" para pixel art nítido.
- Animación: cuadro = `floor(tick / 60 * fps) mod frames` (las animaciones avanzan con Play; al
  editar se ve el cuadro 1). La vista previa del inspector de elemento se anima siempre.
- Hacia dónde mira: el sprite se espeja horizontalmente cuando la entidad va a la izquierda:
  con controlador, según la última tecla izquierda/derecha; con patrulla, según su dirección
  actual. Estado de ejecución (`Entity.facing_left`), no se guarda en el DSL.
- Caché de texturas en el renderer por archivo; detecta cambios por fecha de modificación (al
  editar `heroe.png` en otro programa, Studio lo muestra solo). Lista de archivos con problema
  disponible para Studio y para `capture_frame`.
- Resaltado de selección: lo hace el renderer (mezcla hacia blanco) para que funcione también
  con sprites; reemplaza el clon de mundo con color aclarado que usa Studio hoy.

### Importar

- Solo `.png`. Se copia a `assets/` creando la carpeta si falta. El nombre se limpia
  (espacios y paréntesis → `_`) para que sea válido en `img(...)`. Si ya existe un archivo con
  ese nombre y **el mismo contenido**, se reutiliza; si el contenido es otro, se agrega `-2`,
  `-3`… antes de la extensión.
- El selector nativo corre fuera del hilo de la interfaz (salvo en macOS, donde el sistema lo
  exige en el principal) para que la ventana no quede "sin responder".
- **Adivinar cuadros** ("Crear elemento" desde un archivo): si el ancho es múltiplo exacto del
  alto y mayor que él, `frames = ancho / alto` (tira de cuadros cuadrados); si no, 1. Tamaño
  inicial: alto 1, ancho = proporción de un cuadro. El usuario lo corrige en el inspector.
- El nombre del elemento nuevo sale del nombre del archivo (sin extensión, limpiado); si ya
  existe, se numera.

### IA (MCP)

- `apply_patch` documenta en su descripción `def`, `:<nombre>`, `img(...)`, `-img`,
  `p <id> :<nombre>` y `d :<nombre>`.
- Herramienta nueva `list_assets`: lista los PNG de `assets/` con su tamaño en píxeles (para
  que la IA elija `frames`).
- `capture_frame` dibuja los sprites (usa la carpeta de la escena cargada) y avisa en el texto
  si falta algún archivo.
- `get_entity` muestra el elemento y la imagen de la entidad.

### Git

- `.gitignore` agrega la excepción `!**/assets/**` para que los PNG de `assets/` se suban
  (las capturas sueltas siguen ignoradas).

### Documentación

- `docs/dsl-spec.md`: `def`, copias, `img`, reglas de herencia, parches nuevos.
- `docs/studio.md` (español): sección "Elementos e imágenes" paso a paso.
- Pestaña Ayuda: sección Elementos.
- `README.md`: menciona elementos/sprites y `list_assets`.
- Ejemplo jugable `examples/sprites/` con `escena.dsl` y PNG de pixel art generados.
- Roadmap en `2026-12-18-studio-ui-design.md`: nuevo orden de proyectos.

### Pruebas

- Núcleo: leer/escribir `def` y copias (ida y vuelta estable), ajustes propios, reemplazo de
  elemento conservando ajustes, `p :<nombre>`, `d :<nombre>`, validación de `img`, errores
  claros (`def` con `at`, elemento desconocido), `facing_left`.
- Renderer: escena 2D con un sprite de color conocido → el píxel central tiene ese color;
  imagen faltante → se dibuja la figura y se reporta el archivo; transparencia descartada.
- Studio: construcción de parches de elemento, escaneo de `assets/`, importación (limpieza de
  nombre, reutilizar igual, numerar distinto), adivinar cuadros, nombres libres.
- MCP: `list_assets`, `capture_frame` con sprite, gramática nueva en la descripción.
- Git: `git check-ignore` no ignora `examples/sprites/assets/*.png`.

## Lo que queda a criterio de quien implemente

- Nombres internos de tipos y módulos, y cómo se reparten los widgets compartidos entre las
  pestañas Escena y Elementos.
- Cada cuánto se re-escanea `assets/` (hasta ~1 s está bien).
- Los iconos de la lista de elementos.
- Límite de tamaño de imagen (respetar el máximo del dispositivo; si se pasa, se trata como
  imagen con problema).
