# Nova — juego de demostración de Orbit Engine

![Nova](../../docs/assets/nova-demo.png)

Este es el juego en español; [`examples/nova`](../nova/README.md) es el mismo en inglés.

Nova es una astronauta que cayó en un planeta desconocido. Para volver a casa tiene que
recuperar los **3 núcleos de energía** que activan el portal al final del nivel.

Es un juego de plataformas 2D completo hecho solo con escenas de Orbit Engine (sin código):
pantalla de título, un nivel largo con seis zonas y una pantalla final.

## Jugar

```bash
cargo run -p motor-studio -- examples/nova-es/inicio.dsl
```

Pulsa **Probar juego** (o ▶ Play) y juega con:

| Tecla | Acción |
| --- | --- |
| ← → o A D | Moverse |
| Espacio | Saltar |

- Tienes **5 corazones**. Los pinchos, los slimes y los murciélagos quitan uno; caer a un
  abismo quita uno y te devuelve a la última **baliza** que encendiste.
- Las **estrellas** suman puntos; los **corazones** te curan.
- Con los 3 núcleos el portal se abre. Crúzalo y sube al cohete.

Para probarlo sin ventana (de la pantalla de título al nivel):

```bash
cargo run -p motor-cli -- run examples/nova-es/proyecto.orbit --ticks 300 --inputs "0-300:right"
```

## El nivel

1. **El choque**: la nave de Nova, los controles y el objetivo.
2. **Las colinas**: escalones, un foso de pinchos y el primer núcleo en lo alto de tres
   plataformas, vigilado por un murciélago.
3. **El abismo**: una plataforma que avanza y un ascensor sobre el vacío.
4. **La cueva en ruinas**: antorchas, pinchos, murciélagos y el segundo núcleo sobre unas
   cajas.
5. **La escalada**: plataformas y un ascensor hasta una meseta con el tercer núcleo.
6. **El portal**: el último tramo; el cartel te recuerda cuántos núcleos faltan.

## Qué muestra del motor

- **Elementos compartidos** (`elementos.dsl`): cada cosa del juego se define una vez y las
  tres escenas usan sus copias.
- **Mosaicos** (`img(pasto.png tile=2)`): un suelo de cualquier largo es una sola entidad.
- **Parallax** (`parallax=0.15`): cielo, nubes, montañas, colinas y bosque a distintas
  velocidades, y la **profundidad** con la tercera coordenada de `at(x,y,z)`.
- **Cámara que sigue al jugador**, con límites del nivel, y **marcador** con corazones,
  estrellas y núcleos.
- **Animaciones**: Nova está quieta, camina o salta según lo que hace, y parpadea cuando la
  golpean.
- **Reglas**: variables (`estrellas`, `núcleos` con máximo 3), vida, puntos de control que
  cambian de imagen, el portal que se activa con `on var(núcleos>=3)`, y tres escenas con
  `goto` y `proyecto.orbit` (las estrellas y la vida pasan de una escena a otra).
- **Plataformas móviles** con `+patrol`, que llevan encima a Nova.

## El arte

Todo el pixel art (16 píxeles = 1 unidad, una sola paleta) lo dibuja
`../nova/tools/draw_art.py`. Para volver a generarlo hace falta Python 3 con Pillow:

```bash
python3 examples/nova/tools/draw_art.py
```

Escribe los PNG en `assets/` de las dos versiones. Siempre dibuja lo mismo, así que solo cambia
lo que edites. Las escenas de esta carpeta también se generan: edita las de `examples/nova` y
ejecuta `python3 examples/nova/tools/spanish.py`.
