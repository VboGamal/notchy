# Makes team-letters.txt from the npm packages @fontsource/{barlow-condensed,anton,saira-condensed},
# unpacked under fonts/fontsource-<name>-<version>/ (needs: pip install fonttools brotli).
import glob,re
from fontTools.ttLib import TTFont
from fontTools.pens.recordingPen import DecomposingRecordingPen
out=[]
for key,pat in(("italic","fonts/fontsource-barlow-condensed-*/package/files/barlow-condensed-latin-800-italic.woff2"),("poster","fonts/fontsource-anton-*/package/files/anton-latin-400-normal.woff2"),("square","fonts/fontsource-saira-condensed-*/package/files/saira-condensed-latin-800-normal.woff2")):
    f=TTFont(glob.glob(pat)[0]);n=f["name"];print(key,n.getDebugName(0),"|",f["head"].unitsPerEm,f["OS/2"].sCapHeight)
    k=1000/f["head"].unitsPerEm;gs=f.getGlyphSet();cm=f.getBestCmap();out.append("#"+key)
    for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789":
        p=DecomposingRecordingPen(gs);gs[cm[ord(c)]].draw(p);s=""
        q=lambda t:f"{round(t[0]*k)},{round(-t[1]*k)}"
        for op,a in p.value:
            if op=="moveTo":s+="M"+q(a[0])
            elif op=="lineTo":s+="L"+q(a[0])
            elif op=="qCurveTo":
                pts=list(a)
                for i in range(len(pts)-1):
                    e=pts[i+1] if i==len(pts)-2 else ((pts[i][0]+pts[i+1][0])/2,(pts[i][1]+pts[i+1][1])/2)
                    s+="Q"+q(pts[i])+","+q(e)
            elif op=="curveTo":s+="C"+",".join(q(t) for t in a)
        out.append(f"{c} {round(gs[cm[ord(c)]].width*k)} {s}")
open("team-letters.txt","w").write("\n".join(out)+"\n")
