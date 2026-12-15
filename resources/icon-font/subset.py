import sys
from fontTools.ttLib import TTFont
from fontTools import subset
src, out, codes = sys.argv[1], sys.argv[2], sys.argv[3]
font = TTFont(src, lazy=True)
# The ligature table (icon names as ligatures) is not needed and
# fontTools cannot read this one.
for tag in ("GSUB", "GPOS", "GDEF"):
    if tag in font:
        del font[tag]
opts = subset.Options()
opts.hinting = False
opts.notdef_outline = False
s = subset.Subsetter(opts)
s.populate(unicodes=[int(c, 16) for c in codes.split(",")])
s.subset(font)
font.save(out)
f = TTFont(out)
cm = f.getBestCmap()
print(len(cm), "icons", f["head"].unitsPerEm, "upm", f["hhea"].ascent, f["hhea"].descent,
      [str(n) for n in f["name"].names if n.nameID == 1][:1],
      f.getGlyphSet()[cm[list(cm)[0]]].width)
