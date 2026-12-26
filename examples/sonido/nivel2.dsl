# Orbit Engine: level 2 of the sound example. The same music goes on without a cut.
scene nivel2 mode=2d bg=#22223b music=dia.wav vol=0.6
var monedas=0
def heroe @rect(0.8,1) col(#d62828) +dyn +col +ctrl_basic +hp(3) sfx(jump=salto.wav land=caida.wav hurt=golpe.wav vol=0.8)
def moneda @circle(0.3) col(#ffd54f)
e suelo @rect(20,1) at(4,-0.5) col(#4a4e69) +static +col
e jugador :heroe at(-4,0.5)
e moneda1 :moneda at(2,0.5)
e moneda2 :moneda at(6,0.5)
e salida @rect(1,2) at(12,1) col(#c9ada7) +goal
on touch(:heroe :moneda) -> destroy(other), add(monedas 1), sound(moneda.wav)
on goal -> sound(ganar.wav), win
on dead(:heroe) -> lose
on oob -> respawn
