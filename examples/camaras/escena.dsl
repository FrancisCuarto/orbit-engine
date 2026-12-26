# Orbit Engine: 3D cameras. One follows the player, another shows the lighthouse for a moment.
# Dragging with the right button turns the first one, and the player walks to where it looks.
scene camaras mode=3d bg=#162032
cam principal follow=jugador dist=9 height=1.5 pitch=-22 orbit
cam faro at(6,4,8) look(6,2,0)
e suelo @box(24,1,12) at(0,-0.5,0) col(#38524a) +static +col
e jugador @box(1,2,1) at(-6,1,0) col(#4cc9f0) +dyn +col +ctrl_basic
e placa @box(1.5,0.2,2) at(0,0.1,0) col(#f72585)
e torre @box(1.5,4,1.5) at(6,2,0) col(#ffd166) +static +col +goal
on touch(jugador placa) -> camera(faro 1.5), shake(0.3)
on every(5) -> camera(principal 1)
on goal -> win
on oob -> respawn
