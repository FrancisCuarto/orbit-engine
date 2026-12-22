# Orbit Engine demo "Nova": the title screen. Walk right into the portal to start.
scene title mode=2d bg=#18244f
use elements.dsl

# --- Sky and parallax background
e sky :sky at(0,0,-10)
e clouds :clouds at(0,3.2,-9) @rect(48,4)
e mountains :mountains at(0,0.075,-8) @rect(48,10)
e hills :hills at(0,-0.425,-7) @rect(48,10)
e forest :forest at(0,-0.9,-6) @rect(48,10)

# --- Ground
e ground1 :grass at(-14,6.5) @rect(4,1)
e below1 :dirt at(-14,1.75) @rect(4,8.5)
e ground2 :grass at(1,-0.5) @rect(26,1)
e below2 :dirt at(1,-1.75) @rect(26,1.5)
e ground3 :grass at(16,6.5) @rect(4,1)
e below3 :dirt at(16,1.75) @rect(4,8.5)
e logo :panel at(0,4.6,-0.6) @rect(11,4.5) img(logo.png)
e controls :panel at(-8.5,3.2,-0.6) @rect(6,2) img(controls.png)
e tree1 :tree at(-11,2,-1)
e pink_tree1 :pink_tree at(7,2,-1)
e bush1 :bush at(-2.5,0.5,-0.6)
e mushroom1 :mushroom at(3.5,0.5,-0.5)
e sign_arrow1 :sign_arrow at(8.5,0.5,-0.5)
e tufts1 :tufts at(1,0.25,0.5) @rect(3,0.5)
e entrance :portal at(11.5,1.5,-0.3) img(portal_on.png frames=4 fps=8) +goal

# --- Nova
e nova :nova at(-3,0.5)

on goal -> goto(level1)
