"""Nova exists twice: `examples/nova` (English, the one to edit) and `examples/nova-es`, the same
game with Spanish names. This writes the Spanish scenes from the English ones:

    python3 examples/nova/tools/spanish.py

`draw_art.py` draws the images of both. A new name in a scene goes in WORDS."""

import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
ENGLISH = os.path.join(HERE, "..")
SPANISH = os.path.join(HERE, "..", "..", "nova-es")

# Every name the game invents. Names may end in a number (star12 -> estrella12).
WORDS = {
    # scenes and files
    "title": "inicio", "level": "nivel", "ending": "fin", "elements": "elementos",
    # characters and pick-ups
    "nova": "nova", "star": "estrella", "core": "nucleo", "heart": "corazon", "slime": "slime",
    "bat": "murcielago", "stars": "estrellas", "cores": "núcleos",
    # level pieces
    "grass": "pasto", "dirt": "tierra", "stone": "piedra", "rock": "roca", "stone_fill": "piedra_relleno",
    "platform": "plataforma", "moving_platform": "plataforma_movil", "crate": "caja", "spikes": "pinchos",
    "pit": "vacio", "trigger": "gatillo", "checkpoint": "control", "beacon": "baliza", "beacon_on": "baliza_on",
    "panel": "panel", "portal": "portal", "portal_on": "portal_on", "portal_closed": "portal_cerrado",
    "ground": "suelo", "below": "bajo", "roof": "techo", "back_wall": "muro", "entrance": "entrada",
    "exit": "salida", "invisible": "invisible",
    # decoration
    "tree": "arbol", "pink_tree": "arbol_rosa", "bush": "arbusto", "tufts": "hierba", "mushroom": "hongo",
    "pebble": "piedrita", "crystals": "cristales", "torch": "antorcha", "stalactites": "estalactitas",
    "glow": "brillo", "wall": "pared", "sign_arrow": "cartel_flecha", "sign_jump": "cartel_salto",
    "sign_core": "cartel_nucleo", "crashed_ship": "nave_rota", "rocket": "cohete",
    # boards
    "logo": "titulo", "controls": "controles", "objective": "objetivo", "notice": "aviso", "victory": "victoria",
    # sky and parallax layers
    "sky": "cielo", "clouds": "nubes", "mountains": "montanas", "hills": "colinas", "forest": "bosque",
}
SCENES = ["elements.dsl", "title.dsl", "level1.dsl", "ending.dsl", "proyecto.orbit"]


def translate(text, words=WORDS):
    """`text` with every invented name changed; comments stay as they are."""
    def word(m):
        return words.get(m[1], m[1]) + m[2]

    return "\n".join(
        line if line.startswith("#") else re.sub(r"([^\W\d]+)(\d*)", word, line) for line in text.split("\n")
    )


def main():
    for name in SCENES:
        with open(os.path.join(ENGLISH, name), encoding="utf-8") as f:
            text = translate(f.read()).replace("examples/nova/", "examples/nova-es/")
        with open(os.path.join(SPANISH, translate(name) if name.endswith(".dsl") else name), "w", encoding="utf-8") as f:
            f.write(text)


if __name__ == "__main__":
    main()
