import { sessionLanguage } from "../i18n/session.ts";

// Schéma de la maquette 49. Les traits indiquent le trajet, sans encoder de mesure.
export const diagram = `<svg viewBox="0 0 720 143" aria-hidden="true">
<defs>
<linearGradient id="opt-glass" x2="1" y2="1"><stop stop-color="#9dfffc"/><stop offset=".27" stop-color="#31b9d1"/><stop offset=".55" stop-color="#174b92"/><stop offset=".8" stop-color="#8982e7"/><stop offset="1" stop-color="#fc948f"/></linearGradient>
<linearGradient id="opt-metal" x2=".2" y2="1"><stop stop-color="#576778"/><stop offset=".18" stop-color="#1b2633"/><stop offset=".48" stop-color="#394657"/><stop offset=".75" stop-color="#101524"/><stop offset="1" stop-color="#030612"/></linearGradient>
<linearGradient id="opt-red" x2="0" y2="1"><stop stop-color="#712734"/><stop offset=".09" stop-color="#d04a4f"/><stop offset=".2" stop-color="#ff7772"/><stop offset=".33" stop-color="#cc393e"/><stop offset=".63" stop-color="#8f1b2b"/><stop offset=".82" stop-color="#541323"/><stop offset="1" stop-color="#2a0a13"/></linearGradient>
<linearGradient id="opt-beam"><stop stop-color="#d9edff" stop-opacity=".85"/><stop offset=".5" stop-color="#c1deff" stop-opacity=".35"/><stop offset="1" stop-color="#7ed5ff" stop-opacity=".55"/></linearGradient>
<radialGradient id="opt-lit"><stop stop-color="#eafaff"/><stop offset=".15" stop-color="#72cffa"/><stop offset="1" stop-color="#54aaff" stop-opacity="0"/></radialGradient>
<pattern id="opt-grid" width="6" height="6" patternUnits="userSpaceOnUse"><rect width="6" height="6" fill="#326e87"/><path d="M0 0H6V6" fill="none" stroke="#62d7ec" stroke-width=".8"/></pattern>
<pattern id="opt-vents" width="6" height="70" patternUnits="userSpaceOnUse"><path d="M1 1L1 69" stroke="#190c19" stroke-width="3"/><path d="M3 1L3 69" stroke="#fd8685" stroke-width="1"/></pattern>
</defs>
<g id="opt-link" fill="none" stroke-width="2"><path d="M496 68C550 68 546 47 593 47" stroke="#ff8e88"/><path d="M496 73H593" stroke="#74e4ae"/><path d="M496 78C550 78 546 99 593 99" stroke="#78b8ff"/></g>
<g transform="translate(417 72)">
<path d="M67 -44H78A15 44 0 0 1 78 44H67Z" fill="url(#opt-metal)" stroke="#5d6876"/>
<path d="M0 -49H65A20 49 0 0 1 65 49H0Z" fill="url(#opt-red)" stroke="#bf5154"/>
<path d="M40 -47Q75 -20 40 47M58 -47Q93 -20 58 47" stroke="#47111c" fill="none" stroke-width="2"/>
<path d="M42 -35H64Q78 -5 64 35H42Q56 0 42 -35" fill="url(#opt-vents)"/>
<ellipse rx="25" ry="49" fill="#aa2b35" stroke="#f38279" stroke-width="1.5"/>
<ellipse rx="21" ry="43" fill="#320e19" stroke="#54121d"/>
<path d="M-14 -39H0A18 39 0 0 1 0 39H-14" fill="url(#opt-metal)"/>
<ellipse cx="-14" rx="18" ry="39" fill="#111622" stroke="#8a94a5"/>
<ellipse cx="-14" rx="14" ry="33" fill="#202c43" stroke="#3b516b" stroke-width="2"/>
<rect x="-21" y="-19" width="15" height="38" rx="2" fill="url(#opt-grid)" stroke="#9cdaf5"/>
<path d="M19 -41Q41 -16 29 38" stroke="#ffc7b4" stroke-opacity=".33" fill="none"/>
</g>
<path d="M99 72L280 43L406 62V82L280 101Z" fill="url(#opt-beam)" opacity=".34"/>
<path d="M99 72L280 43L406 62M99 72L280 101L406 82M99 72H406" fill="none" stroke="url(#opt-beam)" stroke-width="1.35"/>
<circle cx="405" cy="72" r="20" fill="url(#opt-lit)" opacity=".85"/>
<g id="opt-ring" transform="translate(280 72) rotate(10)">
<ellipse cx="9" rx="25" ry="52" stroke="#8495ae" fill="url(#opt-metal)"/>
<ellipse rx="26" ry="52" fill="url(#opt-metal)" stroke="#91b3c9"/>
<ellipse rx="22.5" ry="47" fill="#080d16" stroke="#0a1120" stroke-width="3"/>
<ellipse rx="20" ry="45" fill="url(#opt-glass)" fill-opacity=".72" stroke="#82e2f4"/>
<path d="M-17 13Q-18 -26 -2 -42M-12 30Q-12 6 16 -18" stroke="#c1fffb" stroke-width="2.5" stroke-linecap="round" fill="none" opacity=".51"/>
<circle r="23" fill="url(#opt-lit)" opacity=".6"/></g>
<g id="opt-unresolved" transform="translate(280 72)" visibility="hidden"><ellipse rx="27" ry="49" fill="#181e2b" stroke="#ffd084" stroke-dasharray="4 4" stroke-width="2"/><text y="10" text-anchor="middle" fill="#ffd084" font-size="32">?</text></g>
<g id="opt-twice" visibility="hidden" transform="translate(309 39)"><circle r="19" fill="#642530" stroke="#ff988b" stroke-width="1.5"/><text text-anchor="middle" fill="#ffb5a8" font-size="17" font-weight="700" y="6">2×</text></g>
<g id="opt-csv" transform="translate(594 22)">
<path d="M8 0H60L83 23V94Q83 100 76 100H8Q0 100 0 92V8Q0 0 8 0Z" fill="#192739" stroke="#7691ab" stroke-width="1.5"/>
<path d="M60 0V20Q60 23 64 23H83" stroke="#7691ab" fill="#344b66"/>
<g font-size="14" font-weight="680" text-anchor="middle"><text x="41" y="34" fill="#b9cce1">CSV</text>
<g id="opt-channels" transform="translate(18 55)"><text fill="#ff9388">R</text><text x="23" fill="#72dfb0">${sessionLanguage === "fr" ? "V" : "G"}</text><text x="46" fill="#80bfff">B</text></g>
<path id="opt-lines" d="M12 66H70M12 75H70M12 84H70" stroke="#5b7593" stroke-width="2"/>
<g id="opt-factor" visibility="hidden"><rect x="11" y="65" width="60" height="25" rx="5" fill="#324056"/><text x="41" y="83" fill="#ffe1a0">× T</text></g></g>
</g>
</svg>`;

export const icons = {
  good: '<circle cx="12" cy="12" r="9"/><path d="M7.5 12l3 3 6-6"/>',
  stop: '<circle cx="12" cy="12" r="9"/><path d="M6 6l12 12"/>',
  warn: '<path d="M10.4 4.3a1.8 1.8 0 0 1 3.2 0L22 19a1.7 1.7 0 0 1-1.6 2H3.6A1.7 1.7 0 0 1 2 19Z"/><path d="M12 9v5m0 3v.2"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5m0-9v.4"/>',
};
