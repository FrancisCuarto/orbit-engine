# Orbit Engine: a 2D camera with its own limits, a box where it stays still, and zoom.
scene lateral mode=2d bg=#1b2438
cam lateral follow=jugador bounds(-10,-2..26,12) deadzone(2,1) zoom=1.2
e suelo @rect(36,2) at(8,-1) col(#3a5a40) +static +col
e jugador @rect(1,1) at(-4,0.5) col(#4cc9f0) +dyn +col +ctrl_basic
e meta @circle(0.5) at(18,0.5) col(#ffd166) +goal
on goal -> win
on oob -> respawn
