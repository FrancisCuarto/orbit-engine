# Orbit Engine: game logic in 2D. Collect 3 coins (the chest gives the third one: press E
# next to it), the door opens, reach the flag before the time runs out. Spikes hurt.
scene monedas mode=2d bg=#1b2a3a
var monedas=0 max=3
var tiempo=30
def heroe @rect(0.8,1) col(#4fc3f7) +dyn +col +ctrl_basic +hp(3)
def moneda @circle(0.3) col(#ffd54f)
e suelo @rect(40,1) at(10,0) col(#455a64) +static +col
e jugador :heroe at(0,1)
e moneda1 :moneda at(2,1)
e cofre @rect(1,0.8) at(5,0.9) col(#8d6e63)
e moneda2 :moneda at(7,1)
e pinchos @rect(1,0.3) at(10,0.65) col(#e53935) +hazard
e puerta @rect(0.6,3) at(12,2) col(#795548) +static +col
e meta @rect(1,2) at(15,1.5) col(#66bb6a) +goal
on touch(:heroe :moneda) -> destroy(other), add(monedas 1)
on interact(:heroe cofre) -> spawn(:moneda at(8.5,1)), p(cofre col(#5d4037))
on var(monedas>=3) -> p(puerta -col col(#a1887f))
on every(1) -> add(tiempo -1)
on var(tiempo<=0) -> lose
on dead(:heroe) -> lose
on goal -> win
on oob -> respawn
