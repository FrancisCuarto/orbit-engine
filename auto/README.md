# Desarrollo automático de Orbit Engine

Cada noche, sin que tengas que hacer nada, este sistema avanza Orbit Engine:

1. **Planifica** (Claude Opus): toma la siguiente funcionalidad de la hoja de ruta
   (`docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md`), escribe su diseño y su plan, y
   los parte en issues pequeños con la etiqueta `auto`.
2. **Implementa** (Gemini vía `agy`): cada issue en su propia rama `feature/auto-…`, con tests.
3. **Comprueba** (sin IA): `cargo fmt`, `clippy` y tests en tu PC, y después la CI de GitHub en
   Linux, Windows y macOS.
4. **Revisa** (Claude Opus) y, si todo está bien, **integra en `develop`**. `stage` y `main`
   siguen siendo cosa tuya.
5. **Te informa** por tu bot de Telegram: `/status`, `/semanal` y un resumen a las 08:00.

Los domingos, además, compara la hoja de ruta con Godot y propone lo que falte.

## Instalar

Hace falta que `auto/` ya esté en `develop`. Después:

```bash
auto/instalar.sh
```

Comprueba `git`, `gh` (con sesión iniciada), `agy`, `cargo` y Python 3.11+. Clona el repo en
`~/.local/share/orbit-auto/repo`, crea tu configuración y activa el temporizador de las 02:00.

## Cambiar el horario o el presupuesto

Edita `~/.config/orbit-auto/config.toml` (el ejemplo comentado está en `auto/config.ejemplo.toml`):
horario, tareas por noche, modelos de cada papel, reservas de cuota de `agy` y cuántas sesiones
puede usar de tu suscripción de Claude.

- Claude decide siempre (planifica y aprueba). Primero usa la cuota de Claude de `agy`. Si baja de
  la reserva, usa tu suscripción, con un tope de sesiones por noche. Si no queda Claude, esa noche
  no se integra nada y los PRs esperan.
- Antes de cada sesión mira `agy usage` y no lanza nada por debajo de las reservas.

## Pausar y reanudar

- **Pausar:** crea un issue con la etiqueta `pausa`, o sube un archivo `auto/PAUSA` a `develop`.
- **Reanudar:** cierra ese issue o borra el archivo.
- Se pausa solo si tres tareas seguidas necesitan tu ayuda. Te deja un issue explicándolo.

## Cuando algo necesita tu ayuda

Si una tarea falla dos veces, el issue queda con la etiqueta `necesita-humano` y un comentario con
el último error. Arréglalo a mano, o edita el issue y quítale la etiqueta para que lo reintente.

## Ver qué está haciendo

- Telegram: `/status`.
- Registro: `journalctl --user -u orbit-auto -f`.
- Informes: `~/.local/state/orbit-auto/informes/` (`estado.md`, `diario/`, `semanal.md`).
- Probar una noche ahora mismo: `cd ~/.local/share/orbit-auto/repo/auto && python3 -m orbit_auto run`.

## Para desarrolladores

Python solo con la biblioteca estándar. Tests: `python3 -m unittest discover -s auto/tests -t auto`.
La IA nunca hace push, ni abre PRs, ni integra: eso lo hace `orbit_auto/pipeline.py`.
