#!/usr/bin/env python3
"""Procedural environment textures for grip-zero (original artwork, no external assets).
Generates building facades (+emissive lit-window maps), Korean road signs,
a lamp glow sprite and a rumble-strip texture into bevy-game/assets/textures/env/.
"""
import math, os, random, sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
os.makedirs(OUT, exist_ok=True)
KR = "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc"
KR_R = "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"
def font(size, bold=True):
    return ImageFont.truetype(KR if bold else KR_R, size, index=3)  # KR face in TTC

def noise(draw_img, rng, amount=6):
    px = draw_img.load(); w,h = draw_img.size
    for _ in range(w*h//28):
        x,y = rng.randrange(w), rng.randrange(h)
        r,g,b = px[x,y][:3]; d = rng.randint(-amount,amount)
        px[x,y] = (max(0,min(255,r+d)),max(0,min(255,g+d)),max(0,min(255,b+d)))

def facade(name, seed, base, panel, glass_lo, glass_hi, cols, rows, lit_p, band=False, balcony=False):
    rng = random.Random(seed); W=H=512
    img = Image.new("RGB",(W,H),base); em = Image.new("RGB",(W,H),(0,0,0))
    d = ImageDraw.Draw(img); de = ImageDraw.Draw(em)
    # vertical shading
    for y in range(H):
        t=y/H; d.line([(0,y),(W,y)], fill=tuple(int(c*(1.06-0.14*t)) for c in base))
    cw, ch = W/cols, H/rows
    for r in range(rows):
        y0=r*ch
        # floor slab / spandrel band
        d.rectangle([0,y0,W,y0+ch*0.16], fill=panel)
        if band: d.rectangle([0,y0+ch*0.16,W,y0+ch*0.24], fill=tuple(min(255,int(c*1.25)) for c in panel))
        for c in range(cols):
            x0=c*cw; mx,my=cw*0.10,ch*0.26
            wx0,wy0,wx1,wy1=x0+mx,y0+my,x0+cw-mx,y0+ch-ch*0.10
            lit = rng.random()<lit_p
            if lit:
                warm=rng.choice([(255,196,110),(255,214,150),(255,178,92),(255,226,180)])
                d.rectangle([wx0,wy0,wx1,wy1], fill=warm)
                de.rectangle([wx0,wy0,wx1,wy1], fill=warm)
                # curtain split
                if rng.random()<0.6:
                    cx=(wx0+wx1)/2; d.rectangle([cx,wy0,wx1,wy1], fill=tuple(int(v*0.72) for v in warm))
                    de.rectangle([cx,wy0,wx1,wy1], fill=tuple(int(v*0.55) for v in warm))
            else:
                t=rng.random(); sky=rng.random()
                col=tuple(int(glass_lo[i]+(glass_hi[i]-glass_lo[i])*t) for i in range(3))
                if sky<0.25: col=tuple(min(255,int(v*1.5+28)) for v in col)  # sky reflection
                d.rectangle([wx0,wy0,wx1,wy1], fill=col)
                # diagonal reflection streak
                if rng.random()<0.5:
                    d.polygon([(wx0,wy1),(wx0+(wx1-wx0)*0.45,wy0),(wx0+(wx1-wx0)*0.7,wy0),(wx0+(wx1-wx0)*0.25,wy1)],
                              fill=tuple(min(255,int(v*1.35+18)) for v in col))
            d.rectangle([wx0,wy0,wx1,wy1], outline=tuple(int(v*0.55) for v in panel), width=2)
            d.line([( (wx0+wx1)/2,wy0),((wx0+wx1)/2,wy1)], fill=tuple(int(v*0.6) for v in panel), width=1)
            if balcony:
                by=wy1+2; d.rectangle([x0+2,by,x0+cw-2,by+ch*0.07], fill=tuple(min(255,int(v*1.2)) for v in panel))
                for bx in range(int(x0+4),int(x0+cw-4),7):
                    d.line([(bx,by- ch*0.10),(bx,by)], fill=tuple(int(v*0.7) for v in panel), width=1)
                if rng.random()<0.35: d.rectangle([x0+2,by-2,x0+cw-2,by], fill=(235,240,248))  # snow on rail
    # side shading columns (corner pilasters)
    d.rectangle([0,0,10,H], fill=tuple(int(v*0.8) for v in panel))
    d.rectangle([W-10,0,W,H], fill=tuple(int(v*0.8) for v in panel))
    d.rectangle([0,0,W,7], fill=(238,243,250))  # snow parapet line
    noise(img,rng,5)
    img.save(f"{OUT}/{name}.png"); em.save(f"{OUT}/{name}_e.png")

facade("facade_glass", 11, (118,134,152),(92,108,128),(96,128,158),(185,212,235), 8,14,0.08)
facade("facade_resi", 22, (190,180,166),(152,142,130),(96,120,142),(170,194,214), 6,12,0.12, balcony=True)
facade("facade_office",33, (204,208,212),(168,174,180),(104,134,162),(190,216,236),10,12,0.07, band=True)
facade("facade_dark", 44, (94,106,124),(72,84,102),(76,104,134),(160,190,218), 7,16,0.10)
facade("facade_brick",55, (172,142,126),(138,112,98),(92,116,138),(164,190,212), 6,11,0.11, balcony=True)

BLUE=(9,74,160); WHITE=(245,248,252)
def sign_base(w,h,bg=BLUE):
    img=Image.new("RGB",(w,h),bg); d=ImageDraw.Draw(img)
    d.rounded_rectangle([6,6,w-7,h-7],radius=18,outline=WHITE,width=6)
    return img,d
def center(d,cx,y,text,f,fill=WHITE):
    d.text((cx,y),text,font=f,fill=fill,anchor="ma")
    return d.textbbox((cx,y),text,font=f,anchor="ma")[3]

# Direction sign: Seoul / Donghae
img,d=sign_base(512,384)
center(d,180,34,"서울",font(96)); center(d,180,150,"Seoul",font(44,False))
center(d,400,52,"12 km",font(52))
d.polygon([(400,150),(364,216),(386,216),(386,300),(414,300),(414,216),(436,216)],fill=WHITE)
center(d,180,224,"동해",font(76)); center(d,180,312,"Donghae",font(34,False))
img.save(f"{OUT}/sign_seoul.png")

img,d=sign_base(512,384)
center(d,256,36,"강릉",font(100)); center(d,256,158,"Gangneung",font(48,False))
center(d,256,238,"38 km",font(64))
img.save(f"{OUT}/sign_gangneung.png")

img,d=sign_base(512,320)
center(d,256,30,"휴게소",font(92)); center(d,256,148,"Rest Area",font(46,False))
center(d,256,222,"800 m",font(60))
img.save(f"{OUT}/sign_rest.png")

# Gantry sign (wide)
img,d=sign_base(1024,256)
center(d,300,26,"서울 · 동해",font(92)); center(d,300,140,"Seoul · Donghae",font(44,False))
d.polygon([(620,40),(578,112),(604,112),(604,206),(636,206),(636,112),(662,112)],fill=WHITE)
center(d,850,40,"졸음쉼터",font(72)); center(d,850,140,"Drowsy Shelter",font(38,False))
img.save(f"{OUT}/sign_gantry.png")

# Speed limit roundel 80
img=Image.new("RGB",(256,256),WHITE); d=ImageDraw.Draw(img)
d.ellipse([8,8,248,248],outline=(198,32,38),width=30)
d.text((128,128),"80",font=font(104),fill=(18,18,20),anchor="mm")
img.save(f"{OUT}/sign_speed80.png")

# Section-control plate
img=Image.new("RGB",(384,192),WHITE); d=ImageDraw.Draw(img)
d.rounded_rectangle([4,4,380,188],radius=14,outline=(30,30,34),width=5)
center(d,192,18,"구간단속",font(64),fill=(18,18,20))
center(d,192,102,"2.0 km",font(56),fill=(18,18,20))
img.save(f"{OUT}/sign_gugan.png")

# Black-ice warning (yellow diamond style plate)
img=Image.new("RGB",(320,320),(250,196,32)); d=ImageDraw.Draw(img)
d.rounded_rectangle([6,6,314,314],radius=20,outline=(20,20,22),width=7)
center(d,160,34,"결빙주의",font(62),fill=(18,18,20))
# snowflake-ish asterisk
cx,cy=160,205
for a in range(0,180,30):
    dx,dy=58*math.cos(math.radians(a)),58*math.sin(math.radians(a))
    d.line([(cx-dx,cy-dy),(cx+dx,cy+dy)],fill=(18,18,20),width=9)
img.save(f"{OUT}/sign_ice.png")

# Lamp glow sprite (radial, warm)
S=256; img=Image.new("RGBA",(S,S),(0,0,0,0)); px=img.load()
for y in range(S):
    for x in range(S):
        r=math.hypot(x-S/2,y-S/2)/(S/2)
        a=max(0.0,1-r)**2.6
        px[x,y]=(255,214,150,int(255*a))
img.save(f"{OUT}/glow.png")

# Rumble strip: red/white blocks
img=Image.new("RGB",(128,64),(228,230,232)); d=ImageDraw.Draw(img)
d.rectangle([0,0,64,64],fill=(196,44,44))
noise(img,random.Random(7),8)
img.save(f"{OUT}/rumble.png")
print("done", sorted(os.listdir(OUT)))
