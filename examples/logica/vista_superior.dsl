# Orbit Engine: game logic in a top-down 3D game. No gravity and no jumping: the explorer
# moves on the floor (WASD). Pick up both keys to open the exit before the time runs out.
scene vista_superior mode=3d bg=#10141c
var llaves=0 max=2
var tiempo=20
def explorador @box(1,1,1) col(#4fc3f7) +ctrl_basic
def llave @box(0.4,0.4,0.4) col(#ffd54f)
e suelo @box(30,1,30) at(0,-1,0) col(#37474f)
e jugador :explorador at(0,0,0)
e llave1 :llave at(4,0,0)
e llave2 :llave at(4,0,-4)
e salida @box(2,1,2) at(4,0,-8) col(#546e7a)
on touch(:explorador :llave) -> destroy(other), add(llaves 1)
on var(llaves>=2) -> p(salida col(#00e676) +goal)
on every(1) -> add(tiempo -1)
on var(tiempo<=0) -> lose
on goal -> win
