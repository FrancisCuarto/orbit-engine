# Orbit Engine: level 2, seen from above (WASD, no gravity). You come in through the
# entrance; take the last coin and reach the exit. The coin is the shared one, shaped as
# a box here.
scene nivel2 mode=3d bg=#10141c
use elementos.dsl
var monedas=0
def explorador @box(1,1,1) col(#4fc3f7) +ctrl_basic +hp(3)
e suelo @box(30,1,30) at(0,-1,0) col(#37474f)
e jugador :explorador at(-8,0,0)
e entrada @box(1,0.1,1) at(0,0,0) col(#546e7a)
e moneda3 :moneda at(4,0,0) @box(0.4,0.4,0.4)
e salida @box(2,1,2) at(4,0,-6) col(#66bb6a) +goal
on touch(:explorador :moneda) -> destroy(other), add(monedas 1)
on goal -> goto(fin)
