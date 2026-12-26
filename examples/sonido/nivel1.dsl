# Orbit Engine: level 1 of the sound example (see proyecto.orbit). The hero sounds when jumping,
# landing and getting hurt; coins and the door sound through rules.
scene nivel1 mode=2d bg=#87ceeb music=dia.wav vol=0.6
var monedas=0
def heroe @rect(0.8,1) col(#d62828) +dyn +col +ctrl_basic +hp(3) sfx(jump=salto.wav land=caida.wav hurt=golpe.wav vol=0.8)
def moneda @circle(0.3) col(#ffd54f)
e suelo @rect(26,1) at(6,-0.5) col(#588157) +static +col
e plataforma @rect(3,0.4) at(1,1.4) col(#a3b18a) +static +col
e jugador :heroe at(-5,0.5)
e moneda1 :moneda at(1,2.1)
e moneda2 :moneda at(5,0.5)
e pinchos @rect(1,0.4) at(9,0.2) col(#6c757d) +hazard
e puerta @rect(1,2) at(16,1) col(#7f5539)
on touch(:heroe :moneda) -> destroy(other), add(monedas 1), sound(moneda.wav)
on touch(:heroe puerta) -> sound(ganar.wav), goto(nivel2)
on dead(:heroe) -> lose
on oob -> respawn
