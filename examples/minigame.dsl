scene minigame mode=3d bg=#121218
e floor @box(24,1,10) at(0,-0.5,0) col(#2a2a35) +static +col
e player @box(1,2,1) at(-4,3,0) col(#4cc9f0) +dyn +col +ctrl_basic
e plat1 @box(4,0.5,2) at(0,1.5,0) col(#f72585) +col +patrol(0,1.5,0..5,1.5,0 v=2.5)
e goal @sphere(0.8) at(6,1.2,0) col(#ffd166) +static +col +goal

on goal -> win
on oob -> respawn
