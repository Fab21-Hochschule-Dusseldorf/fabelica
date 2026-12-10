Version 4
SymbolType CELL
LINE Normal 0 16 0 36
CIRCLE Normal -4 36 4 44
LINE Normal 0 76 0 96
CIRCLE Normal -4 68 4 76
LINE Normal 3 69 20 42
CIRCLE Normal -44 44 -20 68
LINE Normal -32 56 -32 47
LINE Normal -32 56 -26 60
LINE Normal -20 56 11 56 1
WINDOW 0 24 16 Left 2
WINDOW 3 24 96 Left 2
SYMATTR Value tsw
SYMATTR SpiceLine Tclose=1m Topen=1e9 Ron=1m Roff=1Meg
SYMATTR Prefix X
SYMATTR Description Switch by time: closed from Tclose, open from Topen; before the earlier one in the other state (Tclose=0: closed from the start)
PIN 0 16 NONE 0
PINATTR PinName A
PINATTR SpiceOrder 1
PIN 0 96 NONE 0
PINATTR PinName B
PINATTR SpiceOrder 2
