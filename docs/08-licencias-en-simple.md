# 08 · Licencias explicadas en simple

> No soy abogado y esto no es asesoría legal. Es una guía práctica para entender qué significa cada licencia en este proyecto y poder decidir con tranquilidad. Antes de vender o distribuir comercialmente, conviene una revisión legal.

## 1. La idea en una frase

Una licencia es **el permiso que el autor de algo te da para usarlo, copiarlo y distribuirlo**. Si no hay licencia, por defecto **no tienes permiso** (aunque el código esté público en GitHub).

En una app como esta hay **cuatro cosas distintas** que tienen licencias separadas:

1. **El código de la app** que escribimos nosotros (la licencia que tú elijas).
2. **Las librerías de terceros** que usamos (alphaTab, Tauri, CPAL, etc.).
3. **Los modelos de IA** de separación de stems (los archivos de pesos que descargan).
4. **El contenido**: tabs, canciones, audios, fuentes y temas visuales.

## 2. Las licencias que más te van a aparecer

| Licencia | En simple | Qué te obliga si distribuyes la app |
| --- | --- | --- |
| **MIT / Apache-2.0** | «Haz lo que quieras, incluso vender, solo conserva el aviso de autoría» | Casi nada: incluir el texto de licencia y avisos. Apache además aclara temas de patentes |
| **MPL-2.0** (alphaTab, Symphonia) | «Los archivos de esta librería y sus modificaciones siguen siendo abiertos; tu app alrededor puede ser como quieras» | Si modificas archivos de esa librería, publica esos cambios. Tu código propio puede ser abierto o cerrado |
| **GPLv3** | «Si distribuyes el programa, todo el programa (incluido tu código) debe poder obtenerse bajo GPLv3» | Publicar el código fuente completo de la app y permitir que otros la usen/estudien/modifiquen bajo GPL. No obliga a publicar nada si solo la usas tú |
| **Propietaria** | «Todos los derechos reservados salvo el permiso escrito» | Solo puedes usarla si aceptas su licencia (puede costar dinero o tener condiciones) |
| **Sin licencia declarada** | No hay permiso explícito | Legalmente es riesgoso redistribuir ese material. Se puede usar como descarga opcional bajo responsabilidad del usuario, pero no empaquetarlo en un producto |
| **Solo uso científico / no comercial** | «Puedes investigar con esto, pero no hacer negocio» | No puedes vender ni empaquetar en una app comercial; para uso personal y proyectos abiertos sin fines de lucro es discutible pero habitual |

## 3. Qué significa cada cosa en My Guitar Home

### a) El código de la app (tu decisión)

Dos caminos razonables:

- **GPLv3 (recomendado para este proyecto).** La app es abierta, cualquiera puede estudiarla y mejorarla, y si alguien la redistribuye debe seguir siendo abierta. Ventaja técnica importante: **habilita ASIO** (ver abajo). No impide que tú la uses, la modifiques o incluso cobres por soporte o por copias, siempre que entregues el código bajo GPLv3.
- **MIT / Apache-2.0.** Cualquiera puede cerrar el código en el futuro. Es más «libre» para quien la reciba, pero entonces **no puedes usar ASIO** sin comprar una licencia propietaria a Steinberg, y quedarías limitado a WASAPI en Windows.

> Mientras no distribuyas la app (solo la usas tú o la tienes en GitHub), las obligaciones de publicar código no se activan. Pero si publicas el repo, tiene sentido ponerle una licencia desde el inicio para que otros sepan qué pueden hacer.

### b) ASIO (solo Windows)

ASIO es el sistema de audio de baja latencia en Windows. Su SDK históricamente era propietario; desde **octubre de 2025 Steinberg lo ofrece también bajo GPLv3**. Por eso:

- Si tu proyecto es **GPLv3**, puedes usar ASIO legalmente.
- Si tu proyecto es **MIT/Apache**, para usar ASIO necesitas una licencia comercial de Steinberg. Alternativa: no incluir ASIO y usar **WASAPI** (funciona bien, un poco más de latencia).

Tu caso principal es **Linux + Scarlett 2i2**, así que ASIO no es urgente hoy; afecta sobre todo a usuarios de Windows.

### c) Las librerías de terceros

- **alphaTab** (render de tabs): MPL-2.0. Puedes usarla en una app abierta o cerrada; si modificas sus archivos, publica esas modificaciones. Compatible con GPLv3.
- **Tauri, React, CPAL, Signalsmith Stretch, OxiSynth, rustysynth**: MIT/Apache-2.0 en su mayoría. Solo hay que conservar los avisos de copyright.
- **Rubber Band** (otra librería de time-stretch): es GPL o de pago; por eso elegimos **Signalsmith Stretch (MIT)**.
- **Fuentes** del prototipo (Inter, Fraunces, JetBrains Mono, Anton, Silkscreen): SIL Open Font License, se pueden usar y empaquetar libremente.

### d) Los modelos de separación de stems (la parte más delicada)

Un modelo de IA son dos cosas: el **código** que lo ejecuta y los **pesos** (el archivo entrenado, de cientos de MB). No siempre comparten licencia:

- **Demucs v4 (`htdemucs_6s`)**: el código es MIT, pero el autor aclaró que **los pesos son solo para uso científico** (no comercial). Por eso en el plan lo tratamos como descarga opcional para uso personal, nunca empaquetado en un instalador comercial.
- **BS-RoFormer SW** y **Mel-RoFormer Guitar**: **no declaran licencia**. Funcionan muy bien, pero no hay permiso explícito. Descarga opcional con aviso visible; si algún día quieres vender la app, habría que buscar modelos con licencia comercial o pedir permiso a los autores.
- Nuestra solución de arquitectura: **ningún modelo se incluye en la app**. El usuario decide descargarlo, ve su licencia, y los modelos son «enchufables» (se puede añadir uno nuevo sin rehacer la app). Así el proyecto personal avanza y, si se comercializa, se cambia el catálogo de modelos.

### e) Contenido: tabs, canciones y audio

- Las **tabs y canciones** tienen derechos de autor de sus autores/editoriales. La app no incluye canciones ni tabs con derechos: el usuario importa sus archivos o usa tabs de dominio público/propias.
- **Songsterr**: no es una licencia de código, son sus **términos de servicio**. Permiten buscar y enlazar a su web; no permiten scrapear sus tabs ni automatizar funciones de pago. Por eso la app solo usa su API pública de búsqueda y abre la ficha en el navegador.
- **Presets propios y temas visuales**: son tuyos; puedes licenciarlos como quieras (por ejemplo CC BY 4.0 o la misma licencia del proyecto). Los temas «inspirados» en bandas deben evitar logos, arte de álbumes y nombres registrados; la paleta y la época no son propiedad de nadie.

## 4. Decisión y recomendación para tu caso

**Decidido: `GPL-3.0-or-later`.** El texto completo está en [`LICENSE`](../LICENSE) en la raíz del repositorio. Es coherente con un proyecto abierto y gratuito, te deja usar ASIO sin costo y encaja con alphaTab (MPL-2.0). Se puede cambiar a MIT/Apache más adelante si algún día quieres cerrar el código y estás dispuesto a renunciar a ASIO o pagar su licencia.

Resto de recomendaciones:
2. **Modelos:** no incluirlos en el repo ni en el instalador. En la app: descarga bajo demanda con la licencia visible (como ya está diseñado). En tu uso personal en Linux con la Scarlett, `htdemucs_6s` es el predeterminado práctico; prueba también Mel-RoFormer Guitar si quieres solo quitar la guitarra más rápido.
3. **Contenido:** biblioteca local + importación; catálogo Songsterr solo como búsqueda y enlace. Nada de tabs ni audios de ejemplo con derechos en el repo (los actuales son ficticios y generados).
4. **Temas y prototipo:** propios. Los nombres visibles son inventados (Garaje 91, Chip 8, Fotocopia) y no usan marcas de bandas ni álbumes; los ids internos (`grunge`, `bit8`, `bleach`) no se muestran. Ver [`07-temas-de-pedales.md`](07-temas-de-pedales.md).
5. **Si algún día quieres vender la app:** necesitarás (a) revisar la licencia del código (GPL no te impide vender, pero obliga a entregar el código), (b) licencia comercial de ASIO o solo WASAPI, (c) modelos de separación con licencia comercial o acuerdos con sus autores, y (d) contenido licenciado o solo importado por el usuario. La arquitectura de proveedores ya deja todo eso como piezas intercambiables.

## 5. Preguntas frecuentes

**¿Tengo que publicar mi código si uso GPL?**
Solo cuando distribuyes la app a otras personas (binarios o código). Si la usas tú o la tienes en un repo público, ya está publicado; si distribuyes una versión modificada, quien la reciba debe poder obtener el código correspondiente bajo GPL.

**¿Puedo cobrar por la app si es GPL?**
Sí, la GPL no prohíbe vender copias ni servicios; lo que exige es que quien reciba el binario pueda obtener el código fuente bajo GPL. Muchos proyectos GPL viven de soporte, donaciones o servicios.

**¿Y si uso una librería MIT en un proyecto GPL?**
Sin problema: MIT y Apache-2.0 son compatibles con GPLv3. Solo conserva los avisos de autoría.

**¿Puedo usar alphaTab en una app cerrada?**
Sí. MPL-2.0 es copyleft por archivo: si no modificas alphaTab, no contagia tu código; si lo modificas, esos archivos modificados deben seguir en MPL.

**¿Los modelos descargados son parte de mi app?**
No si no los empaquetas ni los distribuyes: cada usuario los descarga por su cuenta aceptando la licencia. Si los incluyes en tu instalador o los revendes, sí necesitas permiso.

**¿Y las canciones que importa el usuario?**
Son para su uso personal. La app no las comparte ni las sube a ningún servidor.

## 6. Fuentes para profundizar

- alphaTab (MPL-2.0): <https://github.com/CoderLine/alphaTab/blob/develop/LICENSE>
- Licencia de pesos Demucs: <https://github.com/facebookresearch/demucs/issues/327>
- ASIO SDK bajo GPLv3: <https://www.steinberg.net/developers/asiosdk-open/>
- Política de Songsterr: <https://songsterr.com/ai.txt>
- Resumen de GPLv3 (en inglés): <https://www.gnu.org/licenses/quick-guide-gplv3.html>
