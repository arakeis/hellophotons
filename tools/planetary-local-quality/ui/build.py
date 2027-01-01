"""Inline the original fonts, bundled real components and precomputed UI data."""
import base64
from pathlib import Path
import sys

repo=Path(__file__).resolve().parents[3]
output=Path(sys.argv[1])
data=(output/'ui-data.json').read_text()
script=(output/'ui-bundle.js').read_text()
css=Path(__file__).with_name('mockup.css').read_text()
fonts=''.join("@font-face{font-family:'"+family+"';font-style:normal;font-weight:100 900;font-display:swap;src:url(data:font/woff2;base64,"+base64.b64encode((repo/'app/public/home'/filename).read_bytes()).decode()+") format('woff2')}" for family,filename in [('Inter','inter.woff2'),('Outfit','outfit.woff2')])
boot="globalThis.__HP_TEST_LANG__=new URLSearchParams(location.search).get('lang')==='en'?'en':'fr';window.__LQ_DATA__="+data+';'
html='<!doctype html><html lang="fr"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><style>'+fonts+css+'</style><body><script>'+boot+'</script><script>'+script+'</script></body></html>'
(output/'multizone.html').write_text(html)
print(output/'multizone.html')
