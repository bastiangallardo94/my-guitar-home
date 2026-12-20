#!/usr/bin/env python3
"""Genera el arte SVG original de los pedales del prototipo My Guitar Home.

Estilo: serigrafía de fanzine / grunge (tinta negra, papel crema, amarillo,
naranja óxido, azul piscina, verde flannel), con trazo irregular y trama de
puntos. Cada SVG es autocontenido, sin texto incrustado (el nombre lo pone la UI).
"""
import math
from pathlib import Path

INK = '#1d1a16'
CREAM = '#f7f1e3'
PAPER = '#efe8da'
YEL = '#f2c230'
ORA = '#d65a2b'
BLU = '#2f7fa6'
TEAL = '#3e6f62'
RED = '#b02a20'
SKY = '#8fc7dd'
INDIGO = '#34305a'
MINT = '#7cf5c4'

OUT = Path(__file__).resolve().parent.parent / 'img' / 'pedals'
OUT.mkdir(parents=True, exist_ok=True)


def defs(seed=3, dots_opacity='.34'):
    return f'''<defs>
  <filter id="rough" x="-8%" y="-8%" width="116%" height="116%">
    <feTurbulence type="fractalNoise" baseFrequency=".045" numOctaves="2" seed="{seed}" result="n"/>
    <feDisplacementMap in="SourceGraphic" in2="n" scale="2.2" xChannelSelector="R" yChannelSelector="G"/>
  </filter>
  <pattern id="ht" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(32)">
    <circle cx="1.9" cy="1.9" r="1.25" fill="{INK}" opacity="{dots_opacity}"/>
  </pattern>
  <pattern id="htLight" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(32)">
    <circle cx="1.9" cy="1.9" r="1.25" fill="{CREAM}" opacity=".5"/>
  </pattern>
  <clipPath id="bodyClip">
    <rect x="46" y="11" width="108" height="126" rx="13"/>
  </clipPath>
</defs>'''


def knob(cx, cy, inner=CREAM, r=10.5, tick=35):
    rad = math.radians(tick - 90)
    tx = cx + math.cos(rad) * (r - 3.5)
    ty = cy + math.sin(rad) * (r - 3.5)
    return f'''<g>
    <circle cx="{cx}" cy="{cy}" r="{r}" fill="{INK}"/>
    <circle cx="{cx}" cy="{cy}" r="{r - 2.6}" fill="{inner}" stroke="{INK}" stroke-width="1.6"/>
    <path d="M{cx} {cy} L{tx:.1f} {ty:.1f}" stroke="{INK}" stroke-width="2.4" stroke-linecap="round"/>
    <circle cx="{cx}" cy="{cy}" r="1.8" fill="{INK}"/>
  </g>'''


def footswitch(cx=100, cy=116):
    return f'''<g>
    <circle cx="{cx}" cy="{cy}" r="12" fill="{INK}"/>
    <circle cx="{cx}" cy="{cy}" r="8.6" fill="{CREAM}" stroke="{INK}" stroke-width="2.2"/>
    <circle cx="{cx}" cy="{cy}" r="4.2" fill="{CREAM}" stroke="{INK}" stroke-width="2"/>
    <path d="M{cx - 2.2} {cy - 1.6} a3.4 3.4 0 0 1 4.4 0" fill="none" stroke="{INK}" stroke-width="1.6" stroke-linecap="round"/>
  </g>'''


def pedal(body, emblem, face=CREAM, knob_a=CREAM, knob_b=CREAM, led=YEL, seed=3, extra='', rotate=-3, title=''):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 150" role="img" aria-label="{title}">
<title>{title}</title>
{defs(seed)}
<g transform="rotate({rotate} 100 76)">
  <g filter="url(#rough)">
    <!-- sombra dura desplazada -->
    <rect x="52" y="17" width="108" height="126" rx="13" fill="{INK}"/>
    <!-- cuerpo -->
    <g clip-path="url(#bodyClip)">
      <rect x="46" y="11" width="108" height="126" rx="13" fill="{body}"/>
      <rect x="46" y="11" width="108" height="126" fill="url(#ht)"/>
      <path d="M46 11h108v26c-32 9-74 9-108 1Z" fill="#ffffff" opacity=".14"/>
      <path d="M138 11h16v126h-16Z" fill="{INK}" opacity=".10"/>
    </g>
    <rect x="46" y="11" width="108" height="126" rx="13" fill="none" stroke="{INK}" stroke-width="4"/>
    <!-- perillas de jack arriba -->
    <circle cx="72" cy="12" r="4.4" fill="{CREAM}" stroke="{INK}" stroke-width="2.4"/>
    <circle cx="128" cy="12" r="4.4" fill="{CREAM}" stroke="{INK}" stroke-width="2.4"/>
    <!-- placa frontal -->
    <rect x="56" y="21" width="88" height="108" rx="8" fill="{face}" stroke="{INK}" stroke-width="2.6"/>
    <rect x="60.5" y="25.5" width="79" height="99" rx="5" fill="none" stroke="{INK}" stroke-width="1" stroke-dasharray="3 3" opacity=".5"/>
    <!-- tornillos -->
    <circle cx="64" cy="121" r="2.3" fill="{INK}"/>
    <circle cx="136" cy="121" r="2.3" fill="{INK}"/>
    <!-- LED -->
    <circle cx="64" cy="30" r="4.2" fill="{INK}"/>
    <circle cx="64" cy="30" r="2.5" fill="{led}"/>
  </g>
  <!-- emblema -->
  <g filter="url(#rough)">
    {emblem}
  </g>
  {extra}
  {knob(78, 91, knob_a, 10.5, 320)}
  {knob(122, 91, knob_b, 10.5, 40)}
  {footswitch()}
</g>
</svg>
'''


def burst(n, r1, r2, cx=100, cy=49, rot=0, jitter=1.0):
    pts = []
    for i in range(n * 2):
        ang = math.pi * 2 * i / (n * 2) + rot
        r = r2 if i % 2 == 0 else r1
        if i % 2 == 1:
            r *= 0.9 + 0.12 * ((i * 7) % 3) / 2 * jitter
        pts.append(f'{cx + math.cos(ang) * r:.1f},{cy + math.sin(ang) * r:.1f}')
    return ' '.join(pts)


def fur_polygon(cx=100, cy=50, r_base=24, r_tip=36, spikes=14):
    pts = []
    for i in range(spikes * 2):
        ang = math.pi * 2 * i / (spikes * 2) - math.pi / 2
        r = r_tip if i % 2 == 0 else r_base
        if i % 2 == 0:
            r += 3 * math.sin(i * 2.3)
        pts.append(f'{cx + math.cos(ang) * r:.1f},{cy + math.sin(ang) * r:.1f}')
    return ' '.join(pts)


EMBLEMS = {}

# --- Noise Gate: arco de puerta + panel amarillo ---
EMBLEMS['gate'] = (TEAL, f'''
  <path d="M76 74V54c0-15 10-25 24-25s24 10 24 25v20" fill="none" stroke="{INK}" stroke-width="6.5" stroke-linecap="round"/>
  <rect x="86" y="47" width="28" height="28" rx="5" fill="{YEL}" stroke="{INK}" stroke-width="3"/>
  <circle cx="100" cy="58" r="4.6" fill="{INK}"/>
  <path d="M100 60v8" stroke="{INK}" stroke-width="3.4" stroke-linecap="round"/>
  <path d="M66 38l5-5M134 38l-5-5M70 68h5M125 68h5" stroke="{INK}" stroke-width="2.4" stroke-linecap="round"/>
''', dict(knob_a=YEL, knob_b=CREAM, seed=11, title='Noise Gate'))

# --- Compressor: dos barras que aprietan una onda ---
EMBLEMS['comp'] = (BLU, f'''
  <rect x="72" y="31" width="56" height="9" rx="3" fill="{SKY}" stroke="{INK}" stroke-width="3"/>
  <rect x="72" y="60" width="56" height="9" rx="3" fill="{YEL}" stroke="{INK}" stroke-width="3"/>
  <path d="M100 18v8m-4-4 4 4 4-4M100 72v8m-4-4 4 4 4-4" fill="none" stroke="{INK}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M78 50c3-7 6-7 9 0s6 7 9 0 6-7 9 0 6 7 9 0 6-7 8 0" fill="none" stroke="{INK}" stroke-width="4" stroke-linecap="round"/>
  <circle cx="70" cy="50" r="3" fill="{INK}"/><circle cx="130" cy="50" r="3" fill="{INK}"/>
''', dict(knob_a=SKY, knob_b=CREAM, seed=23, title='Compresor'))

# --- Overdrive: rayo con desregistro de color ---
EMBLEMS['drive'] = (YEL, f'''
  <polygon points="108,22 76,54 95,54 87,77 127,42 106,42" fill="{ORA}" transform="translate(3.5 3.5)"/>
  <polygon points="108,22 76,54 95,54 87,77 127,42 106,42" fill="{YEL}" stroke="{INK}" stroke-width="3.4" stroke-linejoin="round"/>
  <path d="M70 30l-5-5M132 68l6 5M132 30l5-5" stroke="{INK}" stroke-width="2.6" stroke-linecap="round"/>
''', dict(knob_a=ORA, knob_b=CREAM, seed=5, title='Overdrive'))

# --- Distortion: estallido con onda cuadrada ---
EMBLEMS['distortion'] = (ORA, f'''
  <polygon points="{burst(9, 20, 33, 100, 49, 0.3)}" fill="{INK}" transform="translate(3 3)"/>
  <polygon points="{burst(9, 20, 33, 100, 49, 0.3)}" fill="{YEL}" stroke="{INK}" stroke-width="3" stroke-linejoin="round"/>
  <polygon points="{burst(7, 11, 19, 100, 49, 0.6)}" fill="{RED}" stroke="{INK}" stroke-width="2.4" stroke-linejoin="round"/>
  <path d="M84 52h6v-10h8v10h6v8h6v-10h6" fill="none" stroke="{CREAM}" stroke-width="4" stroke-linecap="square" stroke-linejoin="miter"/>
''', dict(knob_a=YEL, knob_b=CREAM, seed=17, title='Distortion'))

# --- EQ: tres faders ---
EMBLEMS['eq'] = (CREAM, f'''
  <path d="M80 28v44M100 28v44M120 28v44" stroke="{INK}" stroke-width="3.4" stroke-linecap="round"/>
  <path d="M74 28h12M94 28h12M114 28h12M74 72h12M94 72h12M114 72h12" stroke="{INK}" stroke-width="2" stroke-linecap="round" opacity=".55"/>
  <rect x="72" y="41" width="16" height="10" rx="2.5" fill="{YEL}" stroke="{INK}" stroke-width="2.8"/>
  <rect x="92" y="30" width="16" height="10" rx="2.5" fill="{ORA}" stroke="{INK}" stroke-width="2.8"/>
  <rect x="112" y="55" width="16" height="10" rx="2.5" fill="{SKY}" stroke="{INK}" stroke-width="2.8"/>
''', dict(knob_a=YEL, knob_b=ORA, seed=29, title='EQ 3 bandas'))

# --- Chorus: dos ondas cruzadas ---
EMBLEMS['chorus'] = (BLU, f'''
  <path d="M66 47c8-18 18-18 26 0s18 18 26 0 14-16 22 0" fill="none" stroke="{INK}" stroke-width="7.5" stroke-linecap="round" transform="translate(0 4)" opacity=".9"/>
  <path d="M66 49c8-18 18-18 26 0s18 18 26 0 14-16 22 0" fill="none" stroke="{SKY}" stroke-width="5" stroke-linecap="round"/>
  <path d="M68 61c8-16 18-16 26 0s18 16 26 0 14-14 20 0" fill="none" stroke="{ORA}" stroke-width="4.5" stroke-linecap="round"/>
  <circle cx="82" cy="34" r="3.4" fill="{YEL}" stroke="{INK}" stroke-width="1.8"/>
  <circle cx="118" cy="66" r="3.4" fill="{YEL}" stroke="{INK}" stroke-width="1.8"/>
''', dict(knob_a=SKY, knob_b=YEL, seed=31, title='Chorus'))

# --- Delay: ecos repetidos ---
EMBLEMS['delay'] = (YEL, f'''
  <path d="M86 35a19 19 0 0 1 0 28" fill="none" stroke="{INK}" stroke-width="6.5" stroke-linecap="round"/>
  <path d="M98 29a30 30 0 0 1 0 40" fill="none" stroke="{BLU}" stroke-width="6.5" stroke-linecap="round"/>
  <path d="M112 23a42 42 0 0 1 0 52" fill="none" stroke="{INK}" stroke-width="5" stroke-linecap="round" stroke-dasharray="7 5"/>
  <circle cx="72" cy="49" r="9" fill="{ORA}" stroke="{INK}" stroke-width="3"/>
  <circle cx="72" cy="49" r="3" fill="{CREAM}"/>
  <circle cx="128" cy="49" r="3" fill="{INK}"/>
''', dict(knob_a=ORA, knob_b=CREAM, seed=37, title='Delay'))

# --- Reverb: ondas concéntricas ---
EMBLEMS['reverb'] = (TEAL, f'''
  <ellipse cx="100" cy="50" rx="10" ry="5" fill="{YEL}" stroke="{INK}" stroke-width="2.6"/>
  <ellipse cx="100" cy="50" rx="21" ry="12" fill="none" stroke="{INK}" stroke-width="3.2"/>
  <ellipse cx="100" cy="50" rx="32" ry="19" fill="none" stroke="{SKY}" stroke-width="3.2"/>
  <ellipse cx="100" cy="50" rx="43" ry="26" fill="none" stroke="{INK}" stroke-width="2.4" stroke-dasharray="6 5"/>
  <path d="M70 34v-6M130 66v6M130 34v-6M70 66v6" stroke="{INK}" stroke-width="2.4" stroke-linecap="round"/>
''', dict(knob_a=SKY, knob_b=CREAM, seed=41, title='Reverb'))

# --- Amp: cabezal con válvulas ---
EMBLEMS['amp'] = (CREAM, f'''
  <rect x="72" y="41" width="56" height="27" rx="4" fill="{TEAL}" stroke="{INK}" stroke-width="3"/>
  <rect x="76" y="52" width="48" height="12" rx="2" fill="{INK}" opacity=".82"/>
  <circle cx="84" cy="58" r="3.2" fill="{YEL}"/><circle cx="100" cy="58" r="3.2" fill="{YEL}"/><circle cx="116" cy="58" r="3.2" fill="{YEL}"/>
  <rect x="80" y="31" width="8" height="11" rx="3.5" fill="{YEL}" stroke="{INK}" stroke-width="2.4"/>
  <rect x="96" y="27" width="8" height="15" rx="3.5" fill="{SKY}" stroke="{INK}" stroke-width="2.4"/>
  <rect x="112" y="31" width="8" height="11" rx="3.5" fill="{YEL}" stroke="{INK}" stroke-width="2.4"/>
  <path d="M74 26h52" stroke="{INK}" stroke-width="3" stroke-linecap="round"/>
  <path d="M70 22c8-6 14-6 20 0M110 22c8-6 14-6 20 0" fill="none" stroke="{INK}" stroke-width="2" stroke-linecap="round" opacity=".55"/>
''', dict(knob_a=ORA, knob_b=CREAM, seed=43, title='Amp Clean'))

# --- Cabinet 4x12: cuatro parlantes ---
EMBLEMS['cab'] = (INK, f'''
  <rect x="66" y="27" width="68" height="52" rx="5" fill="{INK}" stroke="{INK}" stroke-width="3"/>
  <rect x="69" y="30" width="62" height="46" rx="3" fill="url(#ht)" opacity=".8"/>
  <g stroke="{INK}" stroke-width="2.2">
    <circle cx="84" cy="42" r="9.5" fill="{CREAM}"/><circle cx="116" cy="42" r="9.5" fill="{CREAM}"/>
    <circle cx="84" cy="66" r="9.5" fill="{CREAM}"/><circle cx="116" cy="66" r="9.5" fill="{CREAM}"/>
  </g>
  <circle cx="84" cy="42" r="3.6" fill="{ORA}"/><circle cx="116" cy="42" r="3.6" fill="{ORA}"/>
  <circle cx="84" cy="66" r="3.6" fill="{ORA}"/><circle cx="116" cy="66" r="3.6" fill="{ORA}"/>
  <circle cx="84" cy="42" r="6" fill="none" stroke="{INK}" stroke-width="1.4"/><circle cx="116" cy="42" r="6" fill="none" stroke="{INK}" stroke-width="1.4"/>
  <circle cx="84" cy="66" r="6" fill="none" stroke="{INK}" stroke-width="1.4"/><circle cx="116" cy="66" r="6" fill="none" stroke="{INK}" stroke-width="1.4"/>
  <path d="M66 38h-5v12h5M134 38h5v12h-5" fill="{YEL}" stroke="{INK}" stroke-width="2"/>
''', dict(knob_a=CREAM, knob_b=CREAM, face=CREAM, seed=47, title='Cabinet 4x12'))

# --- Fuzz: monstruo peludo ---
EMBLEMS['fuzz'] = (ORA, f'''
  <polygon points="{fur_polygon(100, 49, 22, 35, 13)}" fill="{INK}" transform="translate(3 3)"/>
  <polygon points="{fur_polygon(100, 49, 22, 35, 13)}" fill="{YEL}" stroke="{INK}" stroke-width="3" stroke-linejoin="round"/>
  <polygon points="{fur_polygon(100, 49, 17, 26, 13)}" fill="{ORA}" stroke="{INK}" stroke-width="2.6" stroke-linejoin="round"/>
  <circle cx="91" cy="45" r="5.6" fill="{CREAM}" stroke="{INK}" stroke-width="2.2"/>
  <circle cx="109" cy="45" r="5.6" fill="{CREAM}" stroke="{INK}" stroke-width="2.2"/>
  <circle cx="92.5" cy="46" r="2.3" fill="{INK}"/><circle cx="107.5" cy="46" r="2.3" fill="{INK}"/>
  <path d="M88 58l4.5 4 4.5-5 5.5 5 4-5" fill="none" stroke="{INK}" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"/>
''', dict(knob_a=YEL, knob_b=CREAM, seed=53, title='Fuzz'))

# --- Bitcrusher: onda escalonada + píxeles ---
EMBLEMS['bitcrush'] = (INDIGO, f'''
  <path d="M66 69h14V55h12V61h12V39h12V49h16" fill="none" stroke="{INK}" stroke-width="10" stroke-linejoin="miter" stroke-linecap="square" transform="translate(2.5 2.5)"/>
  <path d="M66 69h14V55h12V61h12V39h12V49h16" fill="none" stroke="{MINT}" stroke-width="6.5" stroke-linejoin="miter" stroke-linecap="square"/>
  <rect x="70" y="30" width="6" height="6" fill="{YEL}" stroke="{INK}" stroke-width="1.8"/>
  <rect x="120" y="62" width="6" height="6" fill="{YEL}" stroke="{INK}" stroke-width="1.8"/>
  <rect x="104" y="26" width="4.6" height="4.6" fill="{ORA}" stroke="{INK}" stroke-width="1.6"/>
  <path d="M124 31h8M128 27v8" stroke="{YEL}" stroke-width="2.6" stroke-linecap="square"/>
''', dict(knob_a=MINT, knob_b=YEL, face='#e9e2d0', seed=59, title='Bitcrusher'))

# --- Tube Screamer: válvula con sobrecarga verde ---
EMBLEMS['ts'] = (TEAL, f'''
  <rect x="76" y="34" width="48" height="32" rx="14" fill="{SKY}" stroke="{INK}" stroke-width="3.4"/>
  <path d="M86 44c4-6 8-6 12 0s8 6 12 0 8-6 12 0" fill="none" stroke="{INK}" stroke-width="3.2" stroke-linecap="round"/>
  <path d="M100 30v-8M88 68v6M112 68v6" stroke="{INK}" stroke-width="3.2" stroke-linecap="round"/>
  <path d="M118 26l8-8M126 18h-7M126 18v7" fill="none" stroke="{ORA}" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round"/>
  <circle cx="84" cy="56" r="2.6" fill="{YEL}"/><circle cx="100" cy="56" r="2.6" fill="{YEL}"/><circle cx="116" cy="56" r="2.6" fill="{YEL}"/>
''', dict(knob_a=TEAL, knob_b=CREAM, seed=61, title='Tube Screamer'))

# --- Big Muff: muralla de ondas con recorte ---
EMBLEMS['muff'] = (ORA, f'''
  <path d="M66 60c6-26 14-26 20 0s14 26 20 0 14-26 20 0" fill="none" stroke="{INK}" stroke-width="9" stroke-linecap="round" transform="translate(2.5 2.5)"/>
  <path d="M66 60c6-26 14-26 20 0s14 26 20 0 14-26 20 0" fill="none" stroke="{YEL}" stroke-width="5.5" stroke-linecap="round"/>
  <path d="M70 74h60" stroke="{INK}" stroke-width="4" stroke-linecap="round"/>
  <rect x="78" y="24" width="14" height="8" rx="2" fill="{CREAM}" stroke="{INK}" stroke-width="2.6"/>
  <rect x="108" y="70" width="14" height="8" rx="2" fill="{SKY}" stroke="{INK}" stroke-width="2.6"/>
''', dict(knob_a=ORA, knob_b=YEL, seed=67, title='Big Muff'))

# --- RAT: roedor rabioso + dientes de sierra ---
EMBLEMS['rat'] = (YEL, f'''
  <path d="M78 38l10 12h24l10-12 8 18c2 12-6 22-30 22s-32-10-30-22Z" fill="{CREAM}" stroke="{INK}" stroke-width="3.2" stroke-linejoin="round"/>
  <circle cx="88" cy="54" r="3.2" fill="{INK}"/><circle cx="112" cy="54" r="3.2" fill="{INK}"/>
  <path d="M96 62l4 4 4-4M90 66l-8-2M110 66l8-2" stroke="{INK}" stroke-width="2.6" stroke-linecap="round" fill="none"/>
  <path d="M118 28l10-8M128 20l-6 1M128 20l-1 6" stroke="{RED}" stroke-width="3" stroke-linecap="round"/>
  <path d="M76 72l4 8 5-7 5 8 5-7 5 8 5-7 5 8 5-7 4 6" fill="none" stroke="{INK}" stroke-width="2.2" stroke-linejoin="round"/>
''', dict(knob_a=ORA, knob_b=CREAM, seed=71, title='RAT'))

# --- Phaser: círculos de fase desplazados ---
EMBLEMS['phaser'] = (INDIGO, f'''
  <circle cx="88" cy="50" r="22" fill="none" stroke="{SKY}" stroke-width="4"/>
  <circle cx="112" cy="50" r="22" fill="none" stroke="{ORA}" stroke-width="4" stroke-dasharray="12 7"/>
  <path d="M100 30v40M78 50h44" stroke="{INK}" stroke-width="3" stroke-linecap="round"/>
  <circle cx="100" cy="30" r="4" fill="{YEL}" stroke="{INK}" stroke-width="2"/>
  <circle cx="122" cy="68" r="4" fill="{YEL}" stroke="{INK}" stroke-width="2"/>
''', dict(knob_a=SKY, knob_b=CREAM, seed=73, title='Phaser'))

# --- Flanger: jet plane / alas de barrido ---
EMBLEMS['flanger'] = (BLU, f'''
  <path d="M66 60c10-26 24-34 34-34s24 8 34 34c-12-10-22-14-34-14s-22 4-34 14Z" fill="{SKY}" stroke="{INK}" stroke-width="3.2" stroke-linejoin="round"/>
  <path d="M100 26v44M84 36l16 34M116 36l-16 34" stroke="{INK}" stroke-width="2.4" stroke-linecap="round"/>
  <path d="M72 70c8 6 18 8 28 8s20-2 28-8" fill="none" stroke="{ORA}" stroke-width="4" stroke-linecap="round"/>
  <circle cx="100" cy="50" r="4" fill="{YEL}" stroke="{INK}" stroke-width="2"/>
''', dict(knob_a=SKY, knob_b=YEL, seed=79, title='Flanger'))

# --- Trémolo: pedal de expresión con pulso ---
EMBLEMS['tremolo'] = (TEAL, f'''
  <rect x="70" y="34" width="60" height="34" rx="8" fill="{YEL}" stroke="{INK}" stroke-width="3.4"/>
  <path d="M74 58c4-20 8-20 12 0s8 20 12 0 8-20 12 0 8 16 14 0" fill="none" stroke="{INK}" stroke-width="4" stroke-linecap="round"/>
  <circle cx="100" cy="51" r="4.6" fill="{ORA}" stroke="{INK}" stroke-width="2.2"/>
  <path d="M100 68v8m-6-2 6 2 6-2" fill="none" stroke="{INK}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
''', dict(knob_a=YEL, knob_b=CREAM, seed=83, title='Trémolo'))

# --- Amp NAM: chip neuronal ---
EMBLEMS['nam'] = (INDIGO, f'''
  <rect x="78" y="34" width="44" height="36" rx="5" fill="{MINT}" stroke="{INK}" stroke-width="3.2"/>
  <rect x="86" y="42" width="28" height="20" rx="3" fill="{INDIGO}" stroke="{INK}" stroke-width="2.4"/>
  <path d="M92 56l5-8 5 6 5-8" fill="none" stroke="{MINT}" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M84 34V25M94 34V25M106 34V25M116 34V25M84 70v9M94 70v9M106 70v9M116 70v9" stroke="{INK}" stroke-width="2.6" stroke-linecap="round"/>
  <circle cx="84" cy="23" r="3" fill="{YEL}" stroke="{INK}" stroke-width="1.8"/>
  <circle cx="116" cy="81" r="3" fill="{YEL}" stroke="{INK}" stroke-width="1.8"/>
''', dict(knob_a=MINT, knob_b=YEL, face='#e9e2d0', seed=89, title='Amp NAM'))

# --- Cabinet IR: curva de respuesta de impulso ---
EMBLEMS['ir'] = (INDIGO, f'''
  <path d="M66 58h66" stroke="{INK}" stroke-width="2.4" stroke-linecap="round" opacity=".55"/>
  <path d="M70 58V32l8 26V44l10 14V36l12 22V56l10 2V40l8 18V50l10 8" fill="none" stroke="{INK}" stroke-width="5.5" stroke-linejoin="round" stroke-linecap="round" transform="translate(2 2)"/>
  <path d="M70 58V32l8 26V44l10 14V36l12 22V56l10 2V40l8 18V50l10 8" fill="none" stroke="{YEL}" stroke-width="2.8" stroke-linejoin="round" stroke-linecap="round"/>
  <circle cx="84" cy="28" r="3" fill="{ORA}" stroke="{INK}" stroke-width="1.8"/>
  <circle cx="124" cy="66" r="3" fill="{SKY}" stroke="{INK}" stroke-width="1.8"/>
''', dict(knob_a=YEL, knob_b=SKY, face='#e9e2d0', seed=97, title='Cabinet IR'))

FACES = {
    'gate': TEAL, 'comp': BLU, 'drive': YEL, 'distortion': ORA, 'eq': CREAM,
    'chorus': BLU, 'delay': YEL, 'reverb': TEAL, 'amp': CREAM, 'cab': INK,
    'fuzz': ORA, 'bitcrush': INDIGO,
    'ts': TEAL, 'muff': ORA, 'rat': YEL,
    'phaser': INDIGO, 'flanger': BLU, 'tremolo': TEAL,
    'nam': INDIGO, 'ir': INDIGO,
}

for key, (body, emblem, kw) in EMBLEMS.items():
    face = FACES[key]
    # en cuerpos muy oscuros, la placa frontal clara mantiene contraste
    svg = pedal(body, emblem, face=kw.get('face', CREAM), knob_a=kw.get('knob_a', CREAM), knob_b=kw.get('knob_b', CREAM), seed=kw.get('seed', 3), title=kw.get('title', key))
    (OUT / f'{key}.svg').write_text(svg, encoding='utf-8')
    print('ok', key, len(svg))
print('done ->', OUT)
