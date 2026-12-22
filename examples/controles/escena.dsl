# Orbit Engine: input actions. W also jumps, and the scene's own action "turbo"
# (Shift or gamepad B) makes the player run faster. Try it:
#   motor-cli run examples/controles/escena.dsl --ticks 600 --inputs "0-599:right,5:turbo"
scene controles mode=2d bg=#121218
var turbos=0
input jump=Space,PadA,W
input turbo=Shift,PadB
e suelo @rect(40,1) at(0,-0.5) col(#2a2a35) +static +col
e heroe @rect(0.8,1.2) at(-12,1) col(#4cc9f0) +dyn +col +ctrl_basic
e meta @rect(1,2) at(14,1) col(#ffd166) +static +col +goal
on press(turbo) -> add(turbos 1), p(self v=10)
on goal -> win
