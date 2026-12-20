# Orbit Engine Studio con el estilo de ivorbitgames.online — diseño

Fecha: 2026-12-20 · Estado: aprobado por el dueño

## Por qué

Studio y la web ivorbitgames.online tienen que verse como un mismo producto. Hoy Studio usa el
tema oscuro por defecto de egui; la web es clara, sobria y con un solo color de marca. Este
cambio va antes de seguir sumando funcionalidades.

## Objetivos

- Un único tema claro en Studio con los valores de diseño de la web (abajo).
- Ningún color escrito a mano fuera del tema: los 36 `Color32` sueltos pasan a colores con
  nombre y significado (éxito, aviso, peligro, marca, texto, líneas…).
- Inter como fuente de la interfaz y JetBrains Mono para valores, coordenadas y código; los
  emojis siguen viéndose (las fuentes por defecto de egui quedan como respaldo).
- Todo legible sobre fondo claro (contraste de texto normal ≥ 4.5:1).

## No objetivos

- Modo oscuro o selector de tema (la web no lo tiene).
- Cambiar la distribución de pestañas, paneles o textos.
- Cambiar cómo se ve la escena: el visor 2D/3D lo pinta la escena.

## Anti-objetivos

- Textos o avisos que se lean peor que hoy.
- Glifos que dejen de verse (🧩 y ✕ ya no se ven con la fuente por defecto; no usar glifos nuevos
  sin comprobarlos).
- Depender de fuentes instaladas en la máquina: las fuentes van dentro del binario
  (`include_bytes!`), porque Studio es un producto comercial que corre en cualquier PC.

## Valores de la web (extraídos de su CSS)

| Uso | Valor |
| --- | --- |
| Fondo de la ventana (`--site-canvas`) | `#fbfbfb` |
| Superficie de paneles y tarjetas | `#ffffff` |
| Hundido (campos de texto, fondo de listas) | `#f3f3f4` |
| Hover / seleccionado | `#ececef` / `#eeeef0` |
| Líneas / líneas fuertes / separador | `#e6e6e9` / `#d4d4d8` / `#efeff1` |
| Texto / secundario / apagado / tenue | `#09090b` / `#3f3f46` / `#64636e` / `#81818b` |
| Marca (acción principal, selección, foco) | `#2171cc`; suave `#2171cc` al 7 %; borde al 22 % |
| Éxito | `#1c882d` (suave al 8 %) |
| Aviso | `#b45309` (suave `#d97706` al 8 %) |
| Peligro | no existe en la web: `#c0362c` (decisión nuestra, mismo tono sobrio) |
| Esquinas | botones y campos 9999 px (píldora) → en egui el máximo práctico; tarjetas 12, paneles 16, interiores 6 |
| Sombra flotante (ventanas, menús) | `0 10px 28px -8px #0f172a1f` aprox. |
| Tipografía | Inter (texto), JetBrains Mono (monoespaciada) |

## Enfoque

Elegido: **un módulo de tema central** (`crates/motor-studio/src/theme.rs`) con la paleta como
constantes con nombre, una función que construye `egui::Style`/`Visuals` claros desde esos
valores y otra que instala las fuentes. Todas las pantallas usan esas constantes.

Descartados:
- Cambiar solo el fondo a claro: los colores sueltos están pensados para fondo oscuro (amarillos
  y verdes claros) y quedarían ilegibles.
- Tema claro y oscuro con selector: la web no tiene modo oscuro; el doble de trabajo y de
  pruebas sin pedido del dueño.

## Lo que decidió el dueño

- Mismo estilo que la web, tema claro, sin modo oscuro.
- Claude planifica y revisa; agy implementa.
- Antes de integrar, capturas de Studio para comparar con la web.

## Decisiones nuestras (el dueño puede corregirlas)

- Peligro `#c0362c` (la web no tiene rojo).
- Colores de tipos de tarjeta del tablero de Ideas: marca azul para Entidad, ámbar `#b45309`
  para Regla y violeta `#7c3aed` para Estética, sobre tarjetas blancas con borde.
- El lienzo del tablero de Ideas pasa a `#f3f3f4` con líneas `#e6e6e9`.
- Tamaños de texto: cuerpo 14 px, títulos 18 px, pequeño 12 px (la web usa 16 px, pero Studio es
  una herramienta densa).

## Lo que queda al implementador

- Los nombres exactos de las constantes y cómo agrupar los avisos repetidos.
- Ajustes finos de espaciado si algo queda apretado con Inter.
- Un test que compruebe que el tema se aplica (fondo de panel, color de selección) y que las
  fuentes cargan, sin GPU.
