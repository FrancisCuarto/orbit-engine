# Orbit Engine: level 1 of a three-scene game (see proyecto.orbit). Pick up the coins and
# go through the door; the coins and your health carry over to level 2.
scene nivel1 mode=2d bg=#1b2a3a
var monedas=0
def heroe @rect(0.8,1) col(#4fc3f7) +dyn +col +ctrl_basic +hp(3)
def moneda @circle(0.3) col(#ffd54f)
e suelo @rect(30,1) at(8,0) col(#455a64) +static +col
e jugador :heroe at(0,1)
e moneda1 :moneda at(3,1)
e moneda2 :moneda at(6,1)
e pinchos @rect(1,0.3) at(9,0.65) col(#e53935) +hazard
e puerta @rect(1,2) at(13,1.5) col(#8d6e63)
on touch(:heroe :moneda) -> destroy(other), add(monedas 1)
on touch(:heroe puerta) -> goto(nivel2 at=entrada)
