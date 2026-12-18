# Orbit Engine Studio: asistente de IA (chat dentro de Studio)

Fecha: 2026-12-18 · Estado: aprobado ("si hace todo y arranca con el asistente") · Rama: `feature/agents`

Plan: `docs/superpowers/plans/2026-12-18-agents-assistant.md`

## Intención

Que quien hace el juego **hable con una IA dentro de Studio**, como se hace en Orca: le pide
"agrega tres monedas arriba de la plataforma", ve la escena cambiar en vivo y, si no le gusta,
lo deshace. Es la pieza central del producto: Orbit Engine está pensado para que gente que no
programa arme juegos conversando, sin tocar el DSL.

Restricciones que puso el dueño del proyecto (2026-12-18):

- **Orbit Engine es un producto comercial y tiene que funcionar perfecto** en la máquina de
  cualquier cliente (Windows, macOS, Linux), sin depender de lo que tenga instalado el
  equipo de desarrollo.
- **La IA solo puede tocar el juego**: escena, elementos, imágenes ya importadas, probar el
  nivel y mirarlo. Nada de archivos, comandos ni otras escenas.

Este es el **proyecto 3** del roadmap (`2026-12-18-studio-ui-design.md`). Reemplaza la
decisión de ese documento de manejar las CLIs de agentes instaladas (ver "Enfoques").

## Objetivos

- Panel **Asistente** junto a la escena: conversación, respuestas que aparecen mientras se
  escriben, y una línea simple por cada acción de la IA.
- Elegir **IA y modelo**: Claude (Anthropic), ChatGPT (OpenAI), Gemini (Google), OpenRouter,
  modelos locales (Ollama, LM Studio) y cualquier servicio compatible con el formato de OpenAI.
- Cada cliente conecta **su propia clave**; se guarda en el llavero seguro del sistema.
- **Todo lo que hace la IA en una respuesta es un solo paso de deshacer.**
- Pestaña **Agentes**: conexiones de IA (agregar, probar, quitar), su estado, y qué datos se
  envían a cada proveedor.
- Funciona igual en Windows, macOS y Linux; la verificación automática (CI) suma macOS.
- Guía de usuario (`docs/studio.md`) y pestaña Ayuda explican cómo conectar cada IA, qué
  cuesta y cómo resolver los errores comunes.

## No-objetivos (por ahora)

- **Servicio propio de Orbit Engine** (el cliente no pone clave; paga una suscripción con IA
  incluida). Queda como un proveedor más que se puede sumar después sin rehacer nada.
- Guardar el historial de conversaciones entre sesiones de Studio.
- Mostrar cuánto dinero lleva gastado una conversación.
- Que la IA cree o edite imágenes (usa las que ya están en `assets/`).
- Chat en otras pestañas que no sean Escena.
- Instaladores de Studio para cada sistema (proyecto aparte del roadmap).

## Anti-objetivos (fracaso aunque "funcione")

- Que la IA pueda cambiar algo fuera del juego, o un cambio suyo que no se pueda deshacer.
- Que una clave aparezca en un archivo de escena, en un registro, en la configuración en
  texto, en un mensaje de error o en pantalla después de guardarla.
- Que Studio se congele mientras la IA piensa o espera la red.
- Que a la persona le llegue un error técnico crudo (JSON, códigos HTTP) sin explicar qué
  pasó y qué hacer.
- Que algo funcione solo en la máquina del equipo de desarrollo (CLIs instaladas, cuentas
  propias, rutas locales, particularidades de Wayland).
- Que la IA entre en un bucle sin fin gastando el saldo del cliente.

## Enfoques considerados

| Enfoque | Ventajas | Costos | Decisión |
| --- | --- | --- | --- |
| **A. IA integrada en Orbit Engine, con la clave de cada cliente** | No hay que instalar nada; mismo comportamiento en los tres sistemas; "solo el juego" garantizado porque la IA solo recibe herramientas del juego; dos formatos cubren casi todos los proveedores | El cliente saca una clave y paga el uso al proveedor; hay que mantener dos formatos de comunicación | **Elegido** (2026-12-18) |
| B. Servicio propio de Orbit Engine (servidor con tu clave, suscripción) | Lo más simple para el cliente | Servidor, cuentas, cobros, control de abusos y costo de IA a cargo del negocio | Después, como un proveedor más sobre A |
| C. Manejar las CLIs instaladas (Claude Code, Gemini, OpenCode) | Sin claves; usa la suscripción | El cliente tiene que instalarlas e iniciar sesión; cambian seguido; la restricción depende de cada CLI; **Anthropic no permite que productos de terceros usen el login o la suscripción de claude.ai sin aprobación** ([fuente](https://code.claude.com/docs/en/agent-sdk/overview)) | Descartado (era la decisión anterior) |

Consecuencia: el agente (la conversación con la IA, las llamadas a herramientas y los
reintentos) vive dentro de Orbit Engine, en Rust, y el servidor MCP (`motor-cli mcp`) sigue
existiendo para agentes externos que trabajan sobre archivos.

## Diseño

### Lo que se ve

Pestaña **Escena** con el panel abierto (botón **Asistente** en la barra; se abre y cierra):

```
┌ Orbit Engine Studio ──────────────────────────────────────────────────────────────────┐
│ [Escena] [Elementos] [Ideas] [Agentes] [Ayuda]  ▶ Play … ↶ ↷  Guardar*  Asistente │
├────────────────┬──────────────────────────────────────┬───────────────────────────┤
│ Entidades      │                                      │ IA: Claude ▾  Modelo: … ▾ │
│ …              │                                      │ Nueva conversación        │
│ Inspector      │              Vista                   │───────────────────────────│
│ …              │                                      │ Tú: agrega tres monedas   │
│                │                                      │ arriba de la plataforma   │
│                │                                      │                           │
│                │                                      │ Asistente: Listo, puse    │
│                │                                      │ tres monedas…             │
│                │                                      │  · Leyó la escena         │
│                │                                      │  · Agregó moneda2, moneda3│
│                │                                      │  · Probó el nivel: se gana│
│                │                                      │ [Deshacer estos cambios]  │
│                │                                      │───────────────────────────│
│                │                                      │ Escribe tu pedido…        │
│                │                                      │              [Enviar]     │
└────────────────┴──────────────────────────────────────┴───────────────────────────┘
```

- **Sin conexión configurada**, el panel muestra: "Para usar el asistente, conecta una IA" y
  un botón **Conectar una IA** que lleva a la pestaña Agentes.
- **Enviar**: Enter envía, Shift+Enter hace salto de línea. Mientras la IA trabaja, el botón
  pasa a **Detener** y una línea de estado dice qué hace ("Pensando…", "Probando el nivel…",
  "El servicio está ocupado, reintento en 5 s…").
- **Acciones**: una línea por herramienta usada, en palabras simples, sin DSL. Las lecturas
  ("Leyó la escena", "Miró la escena") se muestran más tenues que los cambios.
- **Deshacer estos cambios** aparece debajo de cada respuesta que cambió la escena. Funciona
  mientras ese sea el último cambio; si después hubo otros, se desactiva y explica: "Hiciste
  otros cambios después; usa Ctrl+Z para volver atrás paso a paso".
- **Cambiar de IA o de modelo** empieza una conversación nueva (avisa antes si hay mensajes).
  **Abrir otra escena** también.
- **Mientras se juega** (Play), no se puede enviar: "Detén el juego (Reset) para pedirle
  cambios al asistente".
- **Mientras la IA trabaja**, la escena se ve en vivo pero no se puede editar a mano, ni
  deshacer/rehacer, ni pulsar Play; Detener la frena en el acto. Así nunca se mezclan cambios
  de la persona y de la IA en el mismo paso. Guardar sigue disponible (guarda lo que se ve).
- Si el archivo de escena **cambia en el disco** mientras la IA trabaja, el aviso de recarga
  espera a que termine la respuesta.
- **Cerrar Studio** mientras la IA trabaja la detiene, cierra su paso de deshacer y después
  sigue el aviso habitual de cambios sin guardar.

Pestaña **Agentes**:

```
Conexiones de IA                                   [Agregar conexión]
┌──────────────────────────────────────────────────────────────────┐
│ Claude (Anthropic) · claude-opus-5-5 · Funciona   [Probar][Editar][Quitar] │
│ Ollama (en tu computadora) · llama… · No responde: ¿está abierto Ollama?   │
└──────────────────────────────────────────────────────────────────┘
Qué se envía: tus mensajes, el texto de la escena y las capturas de la
vista van al proveedor que elijas. Nada más sale de tu computadora.

▸ Para programadores: conectar un agente externo por MCP
```

**Agregar conexión** (paso a paso):

1. Elegir proveedor: Claude (Anthropic), ChatGPT (OpenAI), Gemini (Google), OpenRouter,
   Ollama (en tu computadora), LM Studio (en tu computadora), Otro compatible con OpenAI
   (pide la dirección).
2. Clave (oculta al escribir), con el botón **Conseguir clave** que abre la página del
   proveedor en el navegador. Ollama y LM Studio no piden clave.
3. **Probar**: pide la lista de modelos al proveedor. Si funciona, se guarda y se elige el
   modelo (lista del proveedor, con buscador; si la lista no se puede obtener, se escribe el
   nombre). Si falla, muestra el mensaje en palabras simples y no guarda.

### Proveedores y formatos

Dos formatos cubren todo:

| Formato | Proveedores | Notas |
| --- | --- | --- |
| **Anthropic Messages** | Claude | Formato nativo de Anthropic (no a través de capas compatibles). Lista de modelos desde la API; preselecciona `claude-opus-5-5` si está. |
| **Compatible con OpenAI (Chat Completions)** | ChatGPT, Gemini (su punto compatible), OpenRouter, Ollama, LM Studio, otros | Dirección base configurable por conexión; lista de modelos desde `/models`. |

Reglas comunes:

- Respuestas en streaming (el texto aparece mientras se genera).
- **Reintentos** automáticos ante saturación, límites de uso y fallas de red o del servidor,
  respetando la espera que indique el proveedor; la persona ve que se está reintentando.
- **Tope de pasos**: como máximo 40 herramientas por respuesta. Al llegar, la IA se detiene y
  avisa: "Hice muchos pasos seguidos y paré para que revises. Dime si sigo".
- **Imágenes**: la captura de la vista se envía solo si la conexión tiene activado "Esta IA
  puede ver imágenes" (activado por defecto en Claude, ChatGPT, Gemini y OpenRouter; apagado
  en modelos locales). Si está apagado, la herramienta de captura no se ofrece.
- **Direcciones**: `https` obligatorio, salvo direcciones locales (localhost, 127.x, ::1 y
  redes privadas) para modelos en la propia computadora o la red de la casa/oficina.
- Usa los certificados y el proxy del sistema, para que funcione en redes de empresa.
- Detalles de Anthropic (versión de la API, pensamiento adaptativo, caché de prompt,
  respaldo ante rechazos, bloques de pensamiento que se devuelven sin cambios): se fijan en
  el plan contra la documentación oficial vigente al implementar.
- **El historial solo crece**: los mensajes de la IA se devuelven tal cual (incluidos los
  bloques de pensamiento), nunca se editan ni reordenan. Detener o un error nunca dejan la
  conversación en un estado que el proveedor rechace: si quedó una herramienta sin respuesta,
  se completa con "cancelado por la persona" y la conversación puede seguir.

### Errores, en palabras simples

| Qué pasó | Qué ve la persona |
| --- | --- |
| Clave inválida o sin permiso | "La clave no funciona. Revísala en Agentes." |
| Sin saldo o sin crédito | "Tu cuenta de <proveedor> no tiene saldo. Recárgala en su página y vuelve a intentarlo." |
| Límite de uso / servicio saturado | Reintenta solo; si se agota: "<Proveedor> está muy ocupado. Prueba en un rato." |
| Sin conexión | "No hay conexión con <proveedor>. Revisa internet." (local: "¿Está abierto Ollama?") |
| Modelo inexistente o sin acceso | "Ese modelo no está disponible para tu clave. Elige otro." |
| El modelo no sabe usar herramientas | "Ese modelo no puede editar la escena. Elige otro." |
| Conversación demasiado larga | "La conversación es muy larga. Empieza una nueva." |
| La IA se negó | "La IA no quiso hacer esto. Prueba a pedirlo de otra forma." |

Cualquier otro error muestra un mensaje general y un botón **Copiar detalles** (sin la clave)
para soporte.

### Qué puede hacer la IA (herramientas)

La IA solo recibe estas herramientas; no existe otra forma de tocar nada:

| Herramienta | Qué hace | Línea que ve la persona |
| --- | --- | --- |
| `get_dsl_slice` | Lee la escena (o parte) | "Leyó la escena" |
| `apply_patch` | Cambia la escena con un parche del DSL | "Agregó moneda2", "Cambió jugador", "Borró el elemento murciélago" |
| `simulate` | Prueba el nivel con entradas opcionales, **sobre una copia** (la escena no cambia) | "Probó el nivel: se gana en 2 s" / "se pierde" / "no termina" |
| `get_entity` | Estado de una entidad | (tenue) "Miró jugador" |
| `probe_spatial` | Resumen espacial de la escena | (tenue) "Revisó posiciones" |
| `list_assets` | Lista las imágenes de `assets/` **de la escena abierta** | (tenue) "Revisó las imágenes" |
| `get_feedback` | Lee las notas 📌 de la persona y lo exportado desde Ideas, **sin borrarlas** | (tenue) "Leyó tus notas" |
| `capture_frame` | Captura de la vista tal como la ve la persona (si la conexión ve imágenes) | (tenue) "Miró la escena" |

No se ofrecen: `load_scene`, `save_scene`, rutas de salida, carpetas elegidas por la IA ni
borrar notas. **Guardar es siempre de la persona.**

Las definiciones de herramientas (nombre, descripción, parámetros) y su lógica sobre el
mundo viven **en un solo lugar** compartido por el servidor MCP y el asistente, para que la
descripción del DSL no se desincronice entre ambos.

### Lo que sabe la IA (instrucciones)

- Qué es Orbit Engine y a quién ayuda (personas que no programan).
- La referencia del DSL, tomada de `docs/dsl-spec.md` al compilar, para que nunca quede vieja.
- Reglas: leer la escena antes de cambiarla; cambiarla solo con `apply_patch`; después de
  cambios que afectan cómo se juega, probar con `simulate`; explicar en palabras simples sin
  mostrar DSL salvo que se lo pidan; responder en el idioma de la persona.
- Si la escena cambió desde su última respuesta (la persona editó o deshizo), el siguiente
  mensaje se lo avisa, para que vuelva a leerla y no trabaje sobre algo que ya no está.

### Deshacer (cambios de la IA)

- `EditSession` agrega un **grupo**: al empezar la respuesta se abre; cada `apply_patch` de
  la IA cambia la escena sin crear pasos propios; al terminar (bien, con error o con
  Detener) se cierra y crea **un solo paso** de deshacer, solo si la escena cambió.
- Cada paso del historial sabe si es de la IA y de qué respuesta, para que el botón
  **Deshacer estos cambios** sepa si sigue siendo el último.
- Un parche que falla no cambia nada (los parches son atómicos) y la IA recibe el error para
  corregirse.

### Cómo se arma por dentro (decisiones de Claude)

- **Crate nuevo `motor-agent`**: proveedores, streaming, la conversación con herramientas,
  reintentos y traducción de errores. Sin GPU ni egui, probado por sí solo.
- **Crate nuevo `motor-tools`**: definiciones y lógica de las herramientas, compartidas por
  `motor-cli` (MCP) y `motor-agent`. Lo que necesita a Studio (aplicar parches, capturar) pasa
  por una interfaz que Studio implementa.
- **Hilo aparte**: la IA corre en un hilo de fondo; cuando pide una herramienta, Studio la
  ejecuta en su hilo principal (donde vive la escena y la GPU) y le devuelve el resultado.
  La interfaz nunca se bloquea.
- **HTTP** con `ureq` + `rustls` (sin OpenSSL ni runtime asíncrono), certificados del sistema
  y proxy del sistema.
- **Claves** con `keyring` (Llavero de macOS, Administrador de credenciales de Windows,
  Secret Service en Linux). Si el sistema no tiene llavero, Studio lo dice y usa la clave
  **solo mientras esté abierto**, sin escribirla en disco.
- **Configuración** (conexiones, modelo elegido, "ve imágenes"; nunca claves) en un archivo
  en la carpeta de configuración del sistema operativo.

### Documentación

- `docs/studio.md`: la sección "Hablar con la IA" pasa a explicar el asistente: conectar cada
  proveedor paso a paso, cuánto cuesta (lo cobra el proveedor), qué datos se envían, deshacer,
  Detener, y la tabla de errores. "Próximamente" se actualiza.
- Pestaña Ayuda: el asistente y la pestaña Agentes.
- `README.md` y `CLAUDE.md`: los crates nuevos y la regla de que las herramientas se definen
  en un solo lugar.

### Pruebas

Ninguna prueba usa claves reales ni internet:

- **Servidor falso de proveedor** (un servidor HTTP local dentro de la prueba) que responde
  como Anthropic y como OpenAI, con streams preparados: texto, llamadas a herramientas,
  errores 401/402/404/429/500, cortes de red y rechazos.
- `motor-agent`: qué herramientas se ofrecen (nunca `load_scene`/`save_scene`), historial que
  solo crece, reintentos con espera, tope de 40 pasos, Detener a mitad de stream deja una
  conversación que puede seguir, ninguna clave aparece en mensajes de error.
- `motor-tools`: las mismas pruebas de herramientas que hoy tiene MCP siguen pasando;
  `simulate` no cambia la escena.
- Studio: un grupo de la IA es un solo paso de deshacer; sin cambios no hay paso; el botón
  sabe si sigue siendo el último; no se puede enviar durante Play.
- **Prueba en vivo opcional** (ignorada por defecto): con una clave puesta en una variable de
  entorno, habla con el proveedor real. La corre el dueño del proyecto con su clave antes de
  publicar; la CI no.
- CI: Linux, Windows y **macOS**.

## Lo que queda a criterio de quien implemente

- Nombres internos, estructura de módulos y el formato del archivo de configuración.
- Cómo se dibuja el texto de la IA (texto simple o formato básico).
- Valores de reintento (cantidad y espera máxima) y tiempos de espera de red.
- Las frases exactas de las líneas de acción, respetando el tono de la tabla.
- Modelo sugerido por defecto para cada proveedor compatible con OpenAI (una tabla en el
  código, fácil de actualizar).
