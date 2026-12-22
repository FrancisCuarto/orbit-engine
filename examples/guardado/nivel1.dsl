# Orbit Engine: level 1 of the save/load example (see proyecto.orbit). Pick up the coin,
# touch the campfire to save, then jump across the gap to reach the exit. Falling in the gap
# reloads your last campfire save.
scene nivel1 mode=2d bg=#1b2a3a
var monedas=0
def heroe @rect(0.8,1) col(#4fc3f7) +dyn +col +ctrl_basic
def moneda @circle(0.3) col(#ffd54f)
e suelo1 @rect(14,1) at(0,0) col(#455a64) +static +col
e suelo2 @rect(10,1) at(16,0) col(#455a64) +static +col
e jugador :heroe at(-5,1)
e moneda1 :moneda at(-1.5,1)
e hoguera @rect(0.8,1) at(2,1) col(#ff7043)
e salida @rect(1,2) at(19,1.5) col(#8d6e63)
on touch(:heroe :moneda) -> destroy(other), add(monedas 1)
on touch(:heroe hoguera) -> save
on oob -> respawn, load
on touch(:heroe salida) -> goto(nivel2)
