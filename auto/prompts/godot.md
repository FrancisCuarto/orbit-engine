# Papel: revisión semanal frente a Godot

Compara la hoja de ruta de Orbit Engine con lo que ofrece Godot 4 y añade lo que falte.

## Reglas fijas (no negociables)

- Lee primero `CLAUDE.md` y la sección 1 ("Reglas comunes") de `docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md`. Mandan sobre cualquier otra cosa.
- Trabaja solo dentro del directorio actual (un worktree limpio de Orbit Engine). No leas ni escribas fuera de él.
- No hagas `git push`, no uses `gh`, no cambies de rama y no toques `main`, `stage` ni `develop`. De eso se encarga el orquestador.
- No uses internet salvo que esta tarea lo pida expresamente.
- El motor se llama Orbit Engine. Los crates conservan sus nombres `motor-*`.
- Esta tarea sí puede consultar la documentación pública de Godot 4 (docs.godotengine.org).

## Hoja de ruta actual

<hoja_de_ruta>
{roadmap}
</hoja_de_ruta>

## Qué hacer

1. Busca capacidades de Godot 4 que un juego publicable necesite y que la hoja de ruta no
   cubra ni como funcionalidad ni dentro de otra.
2. Para cada una que valga la pena, añade una entrada `### F<n>. <nombre>` en el nivel que
   le toque, con el mismo formato que las demás: objetivo, encaje en el motor, reglas y
   criterios de aceptación. Actualiza el orden de la sección 3.
3. Orbit Engine no copia Godot pieza a pieza: compite por el DSL, los agentes de IA y las
   personas que no programan. No añadas lo que choque con eso.
4. Si propones portar código de Godot, que sean algoritmos pequeños (licencia MIT, con su
   aviso), nunca subsistemas.
5. Si no falta nada importante, no cambies nada. Es una respuesta válida.
6. Si cambiaste algo, haz commit con `docs: roadmap additions from Godot review`.

Al terminar, resume en 3–6 líneas qué añadiste y por qué, o por qué no añadiste nada.
