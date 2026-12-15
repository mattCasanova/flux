import sys
from fontTools.ttLib import TTFont
from fontTools import subset
src, out, codes = sys.argv[1], sys.argv[2], sys.argv[3]
FAMILY = "Flux Icons"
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
# The source font gives every glyph a left side bearing of 0 though
# its outline starts further right; a rasterizer that trusts the
# bearing draws every icon flush left. Make the bearings true.
glyf, hmtx = font["glyf"], font["hmtx"]
for name in font.getGlyphOrder():
    glyph = glyf[name]
    if glyph.numberOfContours:
        glyph.recalcBounds(glyf)
        advance, _ = hmtx[name]
        hmtx[name] = (advance, glyph.xMin)
# Its own family name, so an installed Lucide of another version
# (whose code points differ) is never picked in its place.
for record in font["name"].names:
    if record.nameID in (1, 4, 16):
        record.string = FAMILY
    elif record.nameID == 6:
        record.string = FAMILY.replace(" ", "")
font.save(out)
f = TTFont(out)
cm = f.getBestCmap()
print(len(cm), "icons", f["head"].unitsPerEm, "upm", f["hhea"].ascent, f["hhea"].descent,
      [str(n) for n in f["name"].names if n.nameID == 1][:1],
      f.getGlyphSet()[cm[list(cm)[0]]].width)
