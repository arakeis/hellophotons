import test from 'node:test';
import assert from 'node:assert/strict';
import { settingsTabs } from '../src/ui/settings-tabs.ts';

function setup() {
  const ids = ['general', 'projects', 'stacking', 'tools', 'about'];
  const panels = new Map(ids.map(id => [`#settings-${id}`, { hidden: id !== 'general', value: id }]));
  const tabs = ids.map(id => Object.assign(new EventTarget(), {
    attrs: { 'aria-controls': `settings-${id}` }, tabIndex: -1,
    getAttribute(key) { return this.attrs[key]; },
    setAttribute(key, value) { this.attrs[key] = value; },
    focus() { this.focused = true; },
  }));
  const scroller = { scrollTop: 100 };
  const nav = settingsTabs({ querySelectorAll: () => tabs, querySelector: key => key === '.settings-content' ? scroller : panels.get(key) });
  return { nav, tabs, panels, scroller };
}

test('la navigation conserve les valeurs et ne montre qu’une rubrique', () => {
  const { nav, panels, tabs, scroller } = setup();
  panels.get('#settings-projects').value = 'Mon projet';
  nav.select('projects'); nav.select('tools'); nav.select('projects');
  assert.equal(panels.get('#settings-projects').value, 'Mon projet');
  assert.equal([...panels.values()].filter(p => !p.hidden).length, 1);
  assert.equal(tabs.filter(t => t.tabIndex === 0).length, 1);
  assert.equal(scroller.scrollTop, 0);
});
test('les flèches bouclent et Fin sélectionne À propos avec le focus', () => {
  const { tabs, panels } = setup();
  const key = value => Object.assign(new Event('keydown', { cancelable: true }), { key: value });
  tabs[0].dispatchEvent(key('ArrowLeft'));
  assert.equal(panels.get('#settings-about').hidden, false);
  assert.equal(tabs[4].focused, true);
  tabs[4].dispatchEvent(key('Home'));
  assert.equal(panels.get('#settings-general').hidden, false);
  tabs[0].dispatchEvent(key('End'));
  assert.equal(panels.get('#settings-about').hidden, false);
});
