# Desarrollo automático de Orbit Engine

Fecha: 2026-12-20 · Estado: diseño, pendiente de aprobación

## 1. Para qué

El dueño del repositorio quiere poner todo el foco en Orbit Engine sin dirigir cada paso.
Cada día el sistema debe avanzar el motor por su cuenta: decidir qué falta, crear los issues,
implementarlos, abrir y fusionar los PRs en `develop`, y mandar un resumen. Todo ello sin
agotar la cuota de Claude, que el dueño también usa para n8n y otros agentes.

**Éxito:** cada mañana hay funcionalidades nuevas en `develop`, con los tests en verde en
Linux, Windows y macOS, y un resumen que se lee en dos minutos. El dueño solo interviene para
promocionar `develop` → `stage` → `main` y cuando algo queda marcado `necesita-humano`.

**Objetivos**

- Vaciar, en orden, la hoja de ruta `docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md`
  (F1–F25) y, una vez por semana, compararla con Godot para añadir lo que falte.
- Crear issues, ramas, PRs y merges a `develop` sin intervención.
- Respetar un presupuesto diario que el dueño puede cambiar en cualquier momento.
- Informar por el bot de Telegram del dueño: `/status`, `/semanal` y un resumen diario automático.

**No objetivos**

- Promocionar a `stage` o `main`. Eso sigue siendo manual.
- Publicar versiones o tocar la web, el vídeo o los instaladores.
- Medir con exactitud la cuota que queda (no hay una forma fiable de leerla).

**Anti-objetivos** (sería un fracaso aunque funcione)

- Que se coma la cuota y deje sin margen a los otros agentes del dueño.
- Que rompa las reglas de `CLAUDE.md` y de la sección 1 de la hoja de ruta: todo en el DSL,
  serializador canónico, parches atómicos, simulación determinista, Studio sin tocar el
  `World`, claves solo por `KeyStore`.
- Que `develop` quede roto o que los PRs se pisen entre sí.
- Que se quede reintentando en bucle una tarea que no sale.
- Que toque `stage`, `main`, los archivos personales del dueño o sus checkouts de trabajo.

## 2. Enfoques considerados

| Enfoque | Ventajas | Inconvenientes |
| --- | --- | --- |
| **A. PC del dueño con temporizador systemd** (elegido) | Usa `agy` y Claude Code ya iniciados en el PC; GPU real para los tests de render; Rust y caché de compilación ya instalados; control fino del presupuesto | El PC tiene que estar encendido en el horario de trabajo |
| B. GitHub Actions con `claude-code-action` | No depende del PC | Repo privado: sesiones de 30–90 min agotan los minutos gratis enseguida; sin GPU; compila desde cero cada vez |
| C. Tareas programadas en la nube de Claude | No depende del PC | Cada ejecución instala Rust de cero; sin GPU; menos control del presupuesto y de la orquestación |

El dueño delegó esta decisión. Se elige **A** y se deja la puerta abierta a migrar a C más
adelante si el PC no está encendido de noche.

## 3. Decisiones ya tomadas por el dueño

- El sistema **hace merge solo a `develop`** cuando la CI pasa en los 3 sistemas y la revisión
  automática lo aprueba. `stage` y `main` siguen siendo manuales.
- Las necesidades salen de lo que tiene Godot (la hoja de ruta existente y su revisión semanal).
- Límite diario de tareas y horario, con margen para los otros agentes.
- Resumen diario de los cambios.

## 4. Cómo funciona

### 4.1 Piezas

Hay tres papeles. Cada uno es una sesión sin interfaz aparte (`agy -p` por defecto, ver 4.3), lanzado por un orquestador. El
orquestador es un script sin IA que decide el orden, el presupuesto y los merges.

1. **Planificador** (Claude Opus, como mucho una vez al día; decide qué se construye y cómo se parte)
   - Si no queda ningún issue `auto` abierto, toma la siguiente funcionalidad de la hoja de
     ruta, siguiendo el orden de la sección 3 de ese documento.
   - Escribe su diseño y su plan en `docs/superpowers/specs/` y `docs/superpowers/plans/`,
     con el mismo formato que los existentes, y los sube en un PR de documentación.
   - Crea issues pequeños con la etiqueta `auto`. Cada issue es un PR: objetivo, criterios de
     aceptación, archivos afectados y el issue del que depende.
   - Una vez por semana (domingo) compara la hoja de ruta con la documentación de Godot y
     propone añadidos en un PR de documentación. Sigue la regla de portar algoritmos pequeños
     con licencia MIT y aviso, nunca subsistemas enteros.
2. **Trabajador** (Gemini vía agy con esfuerzo alto; ejecuta, no decide el diseño)
   - Toma el siguiente issue `auto` cuyas dependencias ya estén fusionadas.
   - Trabaja en un worktree limpio sobre la rama `feature/auto-<n>-<slug>`, creada desde
     `develop` actualizado. Escribe primero los tests, pasa fmt, clippy (`-D warnings`) y
     tests, hace commits convencionales y abre el PR hacia `develop` enlazando el issue.
3. **Revisor** (Claude Opus, una vez por PR; decide si se integra)
   - Lee el diff, el issue y las reglas de `CLAUDE.md` y de la hoja de ruta.
   - Devuelve un veredicto en JSON: `aprobado` o `cambios`, con la lista de problemas.
   - Si pide cambios, el trabajador tiene **un** intento de corrección. Si vuelve a fallar, el
     issue se marca `necesita-humano` y se salta.

**La IA nunca hace merge.** El orquestador fusiona cuando se cumplen las dos condiciones:
la CI está en verde en los 3 sistemas y el revisor devuelve `aprobado`. Así la decisión de
integrar no depende de que un modelo siga las instrucciones.

### 4.2 Un día normal

```text
02:00  temporizador → orquestador
       ├─ ¿existe auto/PAUSA o la etiqueta "pausa" en el repo? → salir
       ├─ sincronizar el clon de trabajo con origin
       ├─ ¿quedan issues "auto" listos? si no → Planificador
       ├─ bucle mientras haya presupuesto y sea antes de las 07:00:
       │     Trabajador → PR → esperar CI → Revisor → merge o corrección/necesita-humano
       └─ si aparece un aviso de límite de uso → parar en seco y anotarlo
07:00  fin de jornada → escribir diario/<hoy>.md y semanal.md
08:00  n8n envía el resumen diario por Telegram
```

### 4.3 Presupuesto (el margen para los otros agentes)

Archivo local `~/.config/orbit-auto/config.toml`, fuera del repo. Valores por defecto:

```toml
horario = "02:00-07:00"      # fuera de este horario no se lanza nada nuevo
tareas_por_dia = 3           # issues implementados como mucho
turnos_por_tarea = 80        # límite de turnos del Trabajador (si el motor lo admite)
turnos_revision = 25
planificador_por_dia = 1
informes = "~/.local/state/orbit-auto/informes"   # carpeta que lee el bot de Telegram

# Motor y modelo de cada papel. motor = "agy" | "claude"
# Papeles que deciden (planificador y revisor): siempre Claude. Primero la bolsa Claude de
# agy; si está por debajo de su reserva, la suscripción de Claude Code con tope diario.
[planificador]
motor = "agy"
modelo = "claude-opus-5-5-high"
esfuerzo = "high"
alternativa = { motor = "claude", modelo = "opus" }
[trabajador]
motor = "agy"
modelo = "<el mejor en la prueba inicial>"
esfuerzo = "high"
[revisor]
motor = "agy"
modelo = "claude-opus-5-5-high"
esfuerzo = "high"
alternativa = { motor = "claude", modelo = "opus" }

# Reservas: por debajo de estos porcentajes de `agy usage` no se lanza nada nuevo
reserva_agy_gemini = 20
reserva_agy_claude = 40
sesiones_suscripcion_por_dia = 4     # tope de sesiones con tu suscripción de Claude Code; 0 = nunca
```

- **Motores: `agy` por defecto.** El dueño paga aparte `agy` (Antigravity CLI), que es barato
  y tiene su propia cuota. Así la suscripción de Claude Code queda entera para sus otros
  agentes. `agy -p` corre sin interfaz, acepta `--model`, `--effort`, `--output-format json` y
  `--json-schema` (útil para el veredicto del revisor), y `agy usage` informa del porcentaje
  restante de cada bolsa (Gemini, y Claude/GPT) en la ventana de 5 horas y en la semanal. El
  orquestador consulta `agy usage` antes de cada sesión y respeta las reservas. Con esto el
  freno deja de ser solo un contador: es la cuota real.
- **Claude decide, agy ejecuta** (decisión del dueño). Planificar y revisar, que es donde se
  decide qué entra en el motor, lo hace siempre Claude Opus: primero con la bolsa Claude de
  agy y, si baja de su reserva, con la suscripción de Claude Code hasta
  `sesiones_suscripcion_por_dia`. Gemini nunca planifica ni aprueba. Si no queda Claude
  disponible, esa noche no se planifica ni se fusiona: el trabajador puede seguir
  implementando issues ya planificados y sus PRs esperan revisión a la noche siguiente.
- El trabajo pesado (implementar y corregir) va en Gemini vía agy, con modelo avanzado y
  esfuerzo alto, porque es barato. La bolsa Claude de agy es la más escasa (30 % restante en
  la semana del 2026-12-20) y se guarda para las decisiones.
- **Prueba inicial para elegir modelos:** el primer paso de la implementación pasa a cada
  candidato de Gemini (los niveles más altos de `agy models`) un mismo issue pequeño del motor
  y compara si pasan los tests y clippy, el número de turnos y el tiempo. Los ganadores quedan
  en la configuración.
- El orquestador tiene una capa de motor con la misma interfaz para `agy` y `claude`: lanzar
  una sesión con prompt, modelo, esfuerzo y tiempo máximo, y devolver texto, JSON, uso y si
  hubo límite de cuota. Cambiar de motor es editar la configuración.
- Cada sesión se lanza con la carga mínima: sin plugins ni skills ajenos al proyecto y sin
  servidores MCP salvo los que la tarea necesite. El constructor verifica cuánto pesa una
  sesión vacía y lo anota en el resumen del primer día.
- Del JSON de salida de cada sesión se guardan los turnos, los tokens y el coste estimado de
  cada sesión, para el resumen.
- Si `claude` informa de que se alcanzó el límite de uso, el orquestador no reintenta: termina
  el día y lo deja escrito.
- Si el PC estaba apagado en el horario, ese día no se trabaja (no se recupera de día, porque
  gastaría cuota mientras el dueño usa sus otros agentes). El resumen lo indica.

### 4.4 Frenos de seguridad

- Interruptor de pausa: el archivo `auto/PAUSA` en `develop` o la etiqueta `pausa` en un issue
  fijado. Para el sistema hasta que se quite.
- Clon propio en `~/.local/share/orbit-auto/repo`, con un worktree por tarea. Nunca toca los
  checkouts del dueño.
- Lista de herramientas permitidas para las sesiones sin supervisión: `cargo`, `git`, `gh`
  (sin `pr merge`), lectura y edición dentro del worktree. Nunca hay push a `main` ni a
  `stage`.
- Cada tarea tiene un tiempo máximo (por defecto 90 minutos). Si se pasa, se aborta y se
  cuenta como fallo.
- Dos fallos en el mismo issue → `necesita-humano`. Tres issues `necesita-humano` seguidos →
  pausa automática y aviso en el resumen.
- Un solo trabajador a la vez, para que los PRs no se pisen. Cada tarea parte de `develop`
  recién actualizado.

### 4.5 Informes por Telegram

El dueño recibe los informes en su bot de Telegram de JobOps
(`~/Descargas/Home Test/jobops-n8n`). Ese bot es un workflow de n8n que corre en Docker en el
mismo PC: "JobOps – Telegram", con un nodo `Router` que reparte los comandos. Los workflows se
generan con `node src/build.mjs` desde `src/code.mjs` y se importan con `scripts/setup.sh`.

**Informes sin gastar tokens.** El orquestador escribe los informes como archivos Markdown,
sin IA, en la carpeta `informes`:

- `estado.md`: se reescribe en cada paso. Dice si está trabajando ahora y en qué, cuánto
  presupuesto del día lleva, si está en pausa, los últimos PRs integrados, los issues
  `necesita-humano` y qué toca después.
- `diario/AAAA-MM-DD.md`: el resumen del día, que se escribe al terminar la jornada.
- `semanal.md`: se regenera cada día a partir de los últimos 7 resúmenes diarios.

La línea sin jerga de cada PR ("ahora puedes…") la escribe el trabajador como parte de su
salida, así que no hace falta una llamada extra a la IA para el informe.

**Contenido del resumen diario** (en español y sin jerga):

- Qué se ha integrado en `develop` (PR, issue y una línea sobre lo que puede hacer ahora el
  usuario de Studio o el agente por MCP).
- Qué quedó abierto o marcado `necesita-humano`, y por qué.
- Consumo del día: sesiones, turnos y tokens frente al presupuesto.
- Qué toca mañana.
- Si `develop` acumula mucho sin promocionar (por defecto, más de 5 PRs), un aviso para
  revisar y pasar a `stage`.

El semanal agrupa lo mismo para los 7 días: funcionalidades terminadas, PRs, consumo total y
avance sobre la hoja de ruta (por ejemplo, "Fase A: 5 de 8").

**En el bot:**

- `/status`: responde con `estado.md`.
- `/semanal`: responde con `semanal.md`.
- **A las 08:00**, un disparador programado de n8n envía `diario/<hoy>.md`. Si no existe (el
  PC estaba apagado en el horario o no hubo trabajo), envía una línea que lo explica.

**Cambios en JobOps** (otro proyecto, sin git):

- `docker-compose.yml`: montar la carpeta `informes` en solo lectura dentro de
  `/home/node/.n8n-files/orbit` (n8n solo puede leer archivos bajo `/home/node/.n8n-files`).
- Workflow nuevo "Orbit – Informes" con dos entradas: el disparador de las 08:00 y una llamada
  desde el Router. Lee el archivo, lo parte si supera el límite de 4096 caracteres de
  Telegram y lo envía solo al chat `TELEGRAM_ALLOWED_CHAT_ID`.
- En el `Router` de "JobOps – Telegram", reconocer `/status` y `/semanal` y pasarlos a
  "Orbit – Informes". Añadirlos al mensaje de `/start` y al README.
- **Cuidado con los gastos:** los gastos del bot viven en los datos estáticos del workflow
  "JobOps – Telegram". Antes de reimportarlo hay que exportar ese workflow desde n8n y
  comprobar que los gastos siguen después. Si reimportar los borrara, el cambio del Router se
  hace de forma que se conserven (por la API de n8n o desde el editor), nunca perdiéndolos.

Además, el resumen diario se publica como issue con la etiqueta `resumen-diario` en el repo,
como copia de respaldo.

### 4.6 Cambios en el repositorio

- `auto/`: el orquestador (Python 3 solo con la biblioteca estándar, más `gh` y `git`), los
  prompts de cada papel, la unidad systemd de usuario (`orbit-auto.timer`,
  más la escritura de informes), el script de instalación `auto/instalar.sh` y un README.
- `CLAUDE.md` y `CONTRIBUTING.md`: la regla de que cada merge necesita el OK del dueño pasa a
  "salvo los merges automáticos a `develop` del sistema `auto/`; `stage` y `main` siguen
  necesitando su OK".
- `.github/workflows/build.yml`: quitar la ejecución en `push` a `develop`. El PR ya probó lo
  mismo, y así se reduce a la mitad el gasto de minutos de Actions (cada ejecución en 3
  sistemas cuesta unos 28 minutos facturados, porque Windows cuenta doble y macOS diez veces).
- Etiquetas en GitHub: `auto`, `necesita-humano`, `pausa`, `resumen-diario`.

## 5. Lo que queda a criterio del constructor

- La forma exacta de los prompts de cada papel y del JSON del revisor.
- Cómo se detecta el aviso de límite de uso (código de salida o texto) y cómo se espera a la
  CI (`gh pr checks --watch` o sondeo).
- El tipo de merge: el mismo que se usa hoy en el repo.
- Cómo se cargan los diseños de la hoja de ruta cuando una funcionalidad ya tiene diseño o
  plan, se reutiliza y no se rehace. F7 (PR #19) sigue su camino manual; el planificador la
  salta mientras ese PR esté abierto.
- Los nombres internos del orquestador y su estructura de estado (un archivo JSON en
  `~/.local/state/orbit-auto/` vale).

Decisiones del autor del diseño, que el dueño puede corregir: Python para el orquestador;
3 tareas al día en horario 02:00–07:00 (confirmado por el dueño); comandos `/status` y `/semanal`; informes escritos sin IA y leídos por n8n desde una carpeta montada; Claude Opus planifica y revisa (decisión del dueño) usando primero la bolsa Claude de agy y después la suscripción con tope de 4 sesiones al día; Gemini vía agy implementa y corrige; quitar la CI en `push` a `develop`; los días con el PC apagado se pierden.
