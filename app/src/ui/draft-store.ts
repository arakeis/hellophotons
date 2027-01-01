/** Brouillons de session isolés par image source et moteur, sans alias mutable. */
export class DraftStore {
  private entries = new Map<string, unknown>();
  set(key: string, value: unknown): void { if (key) { this.entries.delete(key); this.entries.set(key, structuredClone(value)); } }
  get<T>(key: string): T | undefined { const value=this.entries.get(key); return value===undefined?undefined:structuredClone(value) as T; }
  delete(key: string): void { this.entries.delete(key); }
  clear(): void { this.entries.clear(); }
  values(): unknown[] { return structuredClone([...this.entries.values()]); }
}
