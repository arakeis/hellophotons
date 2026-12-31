"""Assemble la maquette autonome à partir des aperçus du test planetary_p3_review."""
from pathlib import Path

here = Path(__file__).resolve().parent
output = here.parents[1] / "target/diagnostics/planetary-p3"
styles = (here.parent / "planetary-p0/parcours.html").read_text().split("<style>")[1].split("</style>")[0]
template = (here / "review.html").read_text()
(output / "review.html").write_text(template.replace("/*STYLE*/", styles).replace(
    "/*DATA*/[]", (output / "cases.json").read_text()))
