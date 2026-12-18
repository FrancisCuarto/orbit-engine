# Consumo de un agente de IA: Orbit Engine frente a Godot (18/12/2026)

## Resultado corto

Para este juego, Orbit Engine costó **un 36 % menos** y tardó **cerca de la mitad**, pero
**no usó menos tokens en total** (usó un 9 % más). La mejora de "10 a 100 veces" **no se
cumple** en una tarea completa: se cumple en el tamaño de los archivos, no en el consumo.

## Cómo se midió

- El mismo pedido (`crear.txt` y después `cambiar.txt`) a agentes nuevos de Claude Code, sin
  contexto previo, con el mismo modelo (Claude Sonnet 5.5, esfuerzo medio).
- 3 corridas por motor y por tarea (12 en total). Las cifras son promedios.
- Orbit Engine: herramientas MCP (`motor-cli mcp`). Godot 4.8 beta 2: archivos y
  `godot --headless`.
- Tokens y costo según informa Claude Code (incluye un modelo auxiliar pequeño que usa solo).
- Los 6 juegos finales se volvieron a probar aparte: todos se pueden ganar y en todos se
  pierde contra los pinchos.

## Cifras

| Crear el juego | Orbit Engine | Godot |
| --- | ---: | ---: |
| Tokens totales | 114.841 | 110.858 |
| · entrada nueva | 13.447 | 15.429 |
| · entrada releída de caché | 97.966 | 87.038 |
| · salida (lo que escribe la IA) | 3.427 | 8.391 |
| Costo (USD) | 0,091 | 0,148 |
| Turnos | 18,3 | 15,7 |
| Tiempo (s) | 24 | 52 |

| Modificar el juego | Orbit Engine | Godot |
| --- | ---: | ---: |
| Tokens totales | 187.508 | 167.563 |
| · entrada nueva | 10.738 | 19.660 |
| · entrada releída de caché | 171.485 | 140.122 |
| · salida | 5.285 | 7.781 |
| Costo (USD) | 0,107 | 0,162 |
| Turnos | 26,0 | 21,7 |
| Tiempo (s) | 40 | 72 |

| Las dos tareas juntas | Orbit Engine | Godot |
| --- | ---: | ---: |
| Tokens totales | 302.349 | 278.421 |
| Tokens de salida | 8.712 | 16.172 |
| Costo (USD) | 0,198 | 0,310 |
| Tiempo (s) | 64 | 123 |

Tamaño del proyecto terminado: unos **540 bytes** en Orbit Engine y **6.400 bytes** en Godot
(unas 12 veces más; incluye los scripts de prueba que Godot obligó a escribir).

## Por qué

- La mayor parte de los tokens es **entrada releída**: en cada turno el agente vuelve a leer
  sus instrucciones y las definiciones de herramientas. Eso pesa mucho más que los archivos,
  sobre todo en un juego tan chico.
- Orbit Engine usó **más turnos** (cargar, aplicar parche, simular, guardar, repetir).
- Lo que se abarata es lo caro: la **salida** (en Godot la IA escribe código, casi el doble).

## Qué no demuestra

- Es **un solo juego, muy chico**, y 3 corridas. En proyectos grandes el tamaño de los
  archivos debería pesar más, pero **no se midió**.
- El juego usa solo cosas que Orbit Engine **ya trae hechas** (gravedad, control, patrulla,
  ganar y perder). Eso lo favorece: fuera de esas reglas, hoy Orbit Engine no puede hacerlo
  y Godot sí.
- No se usó un servidor MCP para Godot (con editor abierto) ni se comparó cómo se ven los
  juegos; ningún agente vio la pantalla.
- En Godot, el agente intentó algún comando no permitido (1 o 2 veces por corrida), lo que
  le sumó algo de consumo.

## Dónde mejorar Orbit Engine

1. Menos turnos: una herramienta que aplique, simule y guarde en una sola llamada.
2. Definiciones de herramientas más cortas.
3. Ajustar la frase del README sobre "10×–100×": hoy solo está respaldada para el tamaño de
   la escena.

## Repetirlo

`correr.sh <godot|orbit> <número> <crear|cambiar>` y después `metricas.py`. Necesita Claude
Code, Godot 4 y `bin/motor-cli` junto a los scripts. Consume de tu cuenta.
