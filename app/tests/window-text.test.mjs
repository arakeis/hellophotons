import assert from "node:assert/strict";
import test from "node:test";
import { translateWindow } from "../src/i18n/window-text.ts";

test("la traduction des nœuds conserve les espaces sans les doubler à chaque rendu", t => {
  class TextNode { constructor(data) { this.data = data; } }
  const previous = { Text: globalThis.Text, NodeFilter: globalThis.NodeFilter };
  globalThis.Text = TextNode;
  globalThis.NodeFilter = { SHOW_COMMENT: 128 };
  t.after(() => {
    for (const [key, value] of Object.entries(previous)) {
      if (value === undefined) delete globalThis[key]; else globalThis[key] = value;
    }
  });
  const nodes = [
    { data: "i18n:ui.window.phaseOne", nextSibling: new TextNode("Phase 1 ·\u00a0") },
    { data: "i18n:ui.window.phaseTwo", nextSibling: new TextNode("Phase 2 ·\u00a0") },
    { data: "i18n:ui.window.preparation", nextSibling: new TextNode("Préparation\n  ") },
  ];
  const doc = {
    documentElement: {}, body: {}, querySelectorAll: () => [],
    createTreeWalker() {
      let index = -1;
      return { nextNode() { this.currentNode = nodes[++index]; return this.currentNode; } };
    },
  };
  const expected = nodes.map(node => node.nextSibling.data);
  translateWindow(doc);
  assert.deepEqual(nodes.map(node => node.nextSibling.data), expected);
  translateWindow(doc);
  assert.deepEqual(nodes.map(node => node.nextSibling.data), expected);
});
