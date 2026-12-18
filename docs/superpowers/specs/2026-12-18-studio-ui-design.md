# Orbit Engine Studio: interfaz renovada, agentes, tablero de ideas y tutorial

Fecha: 2026-12-18 · Estado: aprobado ("metele")

## Intención

Que Orbit Engine Studio lo pueda usar alguien que **no programa**: diseña ideas en un tablero,
le pide cambios a un agente de IA (el que elija, con el modelo que elija, como en Orca),
ve el resultado en vivo y aprende la herramienta con un tutorial paso a paso, sin tocar el DSL.
La documentación es parte del producto, no un extra.

(Lectura del destinatario —"gente que no programa"— propuesta por Claude y aceptada con el
diseño; no fue confirmada explícitamente.)

## Objetivos

- Interfaz organizada en pestañas: **Escena**, **Ideas**, **Agentes**, **Ayuda**.
- Editar la escena a mano (lista de entidades + inspector) con deshacer/rehacer y guardar.
- Ver el estado de agentes y del servidor MCP; chatear con agentes desde Studio y que sus
  cambios se vean en vivo y se puedan deshacer.
- Tablero de ideas (kanban + pizarra) pensado para equipos.
- Tutorial interactivo y guía de primeros pasos.

## No-objetivos

- Edición simultánea en tiempo real entre varias personas (requiere servidor; otro proyecto).
- Terminal embebida para los agentes.
- ~~Pedir claves de API: se usan las CLIs de agentes ya instaladas y su suscripción.~~
  Revertido el 2026-12-18: el asistente usa la clave de cada cliente (ver
  `2026-12-18-agents-design.md`).

## Anti-objetivos (fracaso aunque "funcione")

- Que un cambio del agente o del inspector no se pueda deshacer.
- Que Reset o una recarga borre trabajo sin guardar sin avisar.
- Que el tutorial explique una interfaz que ya no existe.

## Orden (5 proyectos, uno por vez)

1. **Interfaz en pestañas + edición de escena** (este documento lo detalla). Hecho.
2. **Elementos**: sprites, carpeta `assets/` y elementos reutilizables
   (ver `2026-12-18-elements-assets-design.md`). Agregado después; va antes de Agentes porque
   cambia el formato de escena con el que trabaja el agente.
3. **Agentes**: pestaña de estado + chat con selector de agente/modelo + escena compartida.
   Diseño detallado: `2026-12-18-agents-design.md`.
4. **Ideas**: kanban + pizarra guardados como texto en el proyecto (se comparte con git).
5. **Tutorial y documentación** final (con la interfaz ya estable).

La documentación de usuario (`docs/studio.md`) se actualiza en cada proyecto.

## Enfoques considerados (Agentes, decidido ahora porque condiciona el 1)

| Enfoque | Ventajas | Costos | Decisión |
| --- | --- | --- | --- |
| **A. Studio maneja las CLIs instaladas** (`claude`, `gemini`, `opencode`, …) en modo sin terminal, con el MCP de Orbit Engine conectado | Usa la suscripción de cada persona, sin claves; igual que Orca | Hay que adaptar el formato de salida de cada CLI | ~~Elegido~~ **Reemplazado el 2026-12-18** por la IA integrada con clave de cada cliente (`2026-12-18-agents-design.md`): Orbit Engine es comercial, no puede depender de lo instalado, y Anthropic no permite usar la suscripción de claude.ai en productos de terceros |
| B. Llamar a las APIs de modelos directamente | Control total del chat | Claves de API, facturación aparte, un cliente por proveedor | Descartado |
| C. Terminal embebida | Experiencia idéntica a la CLI | Difícil en egui; no se puede integrar deshacer ni estado | Descartado |

Consecuencia para el proyecto 1: **toda edición de la escena pasa por `apply_patch`** y por un
único historial de deshacer, para que en el proyecto de Agentes los cambios del agente entren por el
mismo camino.

## Proyecto 1: diseño detallado

### Lo que se ve

```
┌ Orbit Engine Studio ────────────────────────────────────────────────────┐
│ [Escena] [Ideas] [Ayuda]   ▶ Play ⏭ Paso ⟲ Reset  ↶ ↷  💾 Guardar*   │
├──────────────────┬────────────────────────────────────────────────────┤
│ Entidades  [+ ▾] │                                                    │
│ 🔍 filtro        │                                                    │
│ ▸ floor          │                 Viewport                           │
│ ▸ player  ◀      │                                                    │
│ ▸ plat1          │                                                    │
│──────────────────│                                                    │
│ Inspector        │                                                    │
│ player  [box]    │                                                    │
│ Pos  x y z       │                                                    │
│ Rot  x y z       │                                                    │
│ Color ■          │                                                    │
│ ☑ dyn ☑ col ...  │                                                    │
│ Etiquetas        │                                                    │
│ 📌 Nota para IA  │                                                    │
│ 🗑 Borrar        │                                                    │
│──────────────────│                                                    │
│ Reglas del juego │                                                    │
│ meta → ganar     │                                                    │
├──────────────────┴────────────────────────────────────────────────────┤
│ estado: Cargado: minigame.dsl · tick 0 · Editando                     │
└───────────────────────────────────────────────────────────────────────┘
```

La pestaña **Agentes** aparece con su propio proyecto (no se muestran pestañas vacías).

### Reglas

- **Pestañas**: Escena (lo de arriba), Ideas (el Intent Board actual, movido a pantalla
  completa hasta el proyecto 3), Ayuda (atajos, conceptos y enlaces a la guía; el tutorial
  interactivo llega en el proyecto 4).
- **Editar vs. jugar**: mientras no se pulsó Play la escena está "Editando" y el inspector es
  editable. Al pulsar Play se guarda una foto de la escena; durante el juego (y en pausa a
  mitad de juego) el inspector es de solo lectura. **Reset vuelve a la foto previa a Play**, no
  al archivo en disco, así no se pierden ediciones sin guardar.
- **Selección**: clic en una entidad del viewport (o de la lista) la selecciona y se resalta.
  La nota para la IA (pin) se deja desde el inspector, ya no con un popup al hacer clic.
- **Toda edición = parche**: el inspector genera líneas DSL (`p player at(1,2,0)`,
  `p player -dyn`, `d plat1`, `e box3 @box(1,1,1) at(0,0,0)`, `on goal -> win`) y las aplica
  con `apply_patch`. Cambiar la forma requiere soporte nuevo en el núcleo: `p <id> @box(...)`.
- **Deshacer/rehacer**: historial de fotos de la escena (máx. 100). Ctrl+Z / Ctrl+Shift+Z
  (también Ctrl+Y). Arrastrar un valor numérico cuenta como un solo paso (se registra al
  soltar).
- **Guardar**: Ctrl+S o botón. Con archivo abierto escribe ahí; sin archivo pide una ruta en
  un diálogo simple (campo de texto, sin diálogo nativo). Un `*` indica cambios sin guardar.
  Guardar desde Studio no dispara la recarga automática.
- **Recarga automática con cambios sin guardar**: no se recarga sola; aparece un aviso
  "El archivo cambió en disco — Recargar / Mantener mis cambios".
- **Añadir entidad**: menú `+` con Caja, Esfera, Rectángulo, Círculo, Jugador, Plataforma
  móvil, Meta, Peligro (plantillas con valores razonables), id único automático
  (`box1`, `box2`, …), aparece delante de la cámara/origen y queda seleccionada.
- **Reglas del juego**: tres filas (Meta, Peligro, Caída) con un desplegable
  `nada | ganar | perder | reaparecer`.
- **Idioma**: interfaz en español (como hoy).

### Documentación del proyecto 1

- `docs/studio.md` (en español, como la interfaz): guía de Studio — pestañas, editar, jugar,
  guardar, deshacer, atajos. Decisión de Claude: el README y la referencia técnica siguen en
  inglés; la guía de usuario va en español.
- README enlaza la guía.

### Pruebas

- Núcleo: `p <id> @shape(...)` cambia la forma; error si la forma es inválida.
- Studio (lógica pura, sin GPU): generación de parches desde ediciones del inspector,
  historial deshacer/rehacer (límite, rehacer se borra al editar), ids únicos para entidades
  nuevas, plantillas válidas, decisión de recarga con/sin cambios sin guardar.
- La parte visual se verifica a mano abriendo Studio.

## Lo que queda a criterio de quien implemente

- Organización interna de módulos en `motor-studio`.
- Valores exactos de las plantillas y del paso de los campos numéricos.
- Cómo se resalta la entidad seleccionada (p. ej. aclarar su color al renderizar).
