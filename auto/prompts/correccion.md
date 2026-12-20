# Papel: corrección

En este worktree ya hay trabajo hecho para un issue de Orbit Engine. Arregla exactamente los
problemas de la lista, sin rehacer nada más.

## Reglas fijas (no negociables)

- Lee primero `CLAUDE.md` y la sección 1 ("Reglas comunes") de `docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md`. Mandan sobre cualquier otra cosa.
- Trabaja solo dentro del directorio actual (un worktree limpio de Orbit Engine). No leas ni escribas fuera de él.
- No hagas `git push`, no uses `gh`, no cambies de rama y no toques `main`, `stage` ni `develop`. De eso se encarga el orquestador.
- No uses internet salvo que esta tarea lo pida expresamente.
- El motor se llama Orbit Engine. Los crates conservan sus nombres `motor-*`.

## Problemas que arreglar

<problemas>
{problemas}
</problemas>

## Cómo trabajar

1. Si un problema es un fallo de test o de clippy, reprodúcelo antes de arreglarlo.
2. Arregla la causa, no el síntoma. No desactives tests ni avisos de clippy.
3. Vuelve a pasar `cargo fmt --all -- --check`,
   `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`.
4. Haz commit con `fix: <qué arreglaste>`.

Responde solo con el JSON del esquema (el mismo que el del implementador).
