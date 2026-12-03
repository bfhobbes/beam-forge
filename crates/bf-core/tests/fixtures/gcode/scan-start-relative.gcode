; LightBurn-style "current position" output: everything relative to where
; the head starts. A 20 x 20 square 10 mm up and right of the start, then a
; half circle bulging above its top edge.
G00 G17 G40 G21 G54
G91
M4
; Cut @ 1000 mm/min, 50% power
G0 X10 Y10
G1 X20 S500 F1000
G1 Y20
G3 X-20 Y0 I-10 J0
G1 Y-20
G1 S0
M5
G0 X-10 Y-10
G90
M2
