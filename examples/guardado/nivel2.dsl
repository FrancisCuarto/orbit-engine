# Orbit Engine: level 2 of the save/load example. Entering this scene triggers autosave
# (slot 'auto'); reach the goal to win.
scene nivel2 mode=2d bg=#1b2a3a
var monedas=0
def heroe @rect(0.8,1) col(#4fc3f7) +dyn +col +ctrl_basic
e suelo @rect(14,1) at(0,0) col(#455a64) +static +col
e jugador :heroe at(-4,1)
e meta @rect(1,2) at(4,1.5) col(#66bb6a) +goal
on goal -> win
on oob -> respawn, load(auto)
