---
rubrique: Parcours
titre: "How the mini-wiki works"
resume: "Each article is a Markdown file. Its header supplies the title and summary for the index, search results and pop-up definitions."
mots: ["documentation", "Markdown", "tooltip", "template", "PHP", "offline"]
---

## The idea

Each file starts with a title, a summary and a category. The explanation follows. When the interface encounters a link such as [[histogram|histogramme]], it looks up the article by its identifier and displays its summary.

Think of a PHP template that receives a database row. The same field can appear in both a list and a detail view. Here the data comes from Markdown files bundled with the application.

## Exercise

Search the index for “grain”, open **Reduce noise** and follow the link to [[MAD|mad]]. Select **Back** to return to the noise article, then again to return to the search results.
