# Écrit un cube STL binaire de 20 mm (essai de découpe).
import struct, sys
s = 20.0
v = [(x,y,z) for x in (0,s) for y in (0,s) for z in (0,s)]
f = [(0,2,3),(0,3,1),(4,5,7),(4,7,6),(0,1,5),(0,5,4),(2,6,7),(2,7,3),(0,4,6),(0,6,2),(1,3,7),(1,7,5)]
with open(sys.argv[1], "wb") as o:
    o.write(b"\0"*80); o.write(struct.pack("<I", len(f)))
    for t in f:
        o.write(struct.pack("<3f", 0,0,0))
        for i in t: o.write(struct.pack("<3f", *v[i]))
        o.write(b"\0\0")
