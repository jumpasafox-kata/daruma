// MIDI input for controllers.
//
// Two sources feed one handler: Web MIDI where the browser has it (Chromium,
// WebView2), and the native host's own MIDI thread, which is what makes a
// controller work in the macOS app — WKWebView has no Web MIDI at all.

export type MidiNoteHandler = (note: number, vel: number, on: boolean) => void;
export type MidiCC = (cc: number, value: number, channel: number) => void;

export class MidiHub {
  /** Called for every note on/off from any source. */
  handler: MidiNoteHandler | null = null;
  /** Called for every control-change, 0..127, from any source. */
  ccHandler: MidiCC | null = null;
  /** Names of the Web MIDI inputs that are open. */
  devices: string[] = [];
  /** Why Web MIDI is not running, or null. */
  problem: string | null = null;
  onDevices: (() => void) | null = null;

  private access: MIDIAccess | null = null;

  /** Ask the browser for MIDI. Safe to call when it is unsupported. */
  async start(): Promise<boolean> {
    const nav = navigator as unknown as {
      requestMIDIAccess?: (opts?: { sysex?: boolean }) => Promise<MIDIAccess>;
    };
    if (typeof nav.requestMIDIAccess !== 'function') {
      // Expected in the macOS app: the native host supplies MIDI there.
      this.problem = 'no Web MIDI in this window';
      this.onDevices?.();
      return false;
    }
    try {
      const access = await nav.requestMIDIAccess({ sysex: false });
      this.access = access;
      access.onstatechange = () => this.bind();
      this.bind();
      this.problem = null;
      return true;
    } catch (err) {
      this.problem = 'blocked by the browser';
      this.onDevices?.();
      return false;
    }
  }

  /** A note arriving from the native host's MIDI thread. */
  feed(note: number, vel: number, on: boolean): void {
    this.handler?.(note, vel, on);
  }

  /** A CC arriving from the native host's MIDI thread. */
  feedCC(cc: number, value: number, channel = 0): void {
    this.ccHandler?.(cc, value, channel);
  }

  /** Device names reported by the native host. */
  setDevices(names: string[]): void {
    this.nativeDevices = names;
    this.onDevices?.();
  }

  nativeDevices: string[] = [];

  private bind(): void {
    if (!this.access) return;
    const names: string[] = [];
    for (const input of Array.from(this.access.inputs.values())) {
      const name = input.name ?? input.id;
      names.push(name);
      input.onmidimessage = (e) => this.handleData(e.data);
    }
    this.devices = names;
    this.onDevices?.();
  }

  private handleData(data: Uint8Array | null | undefined): void {
    if (!data || data.length < 2) return;
    const status = (data[0] ?? 0) & 0xf0;
    const note = data[1] ?? 0;
    const value = data[2] ?? 0;
    if (status === 0x90 && value > 0) this.handler?.(note, value / 127, true);
    else if (status === 0x80 || (status === 0x90 && value === 0)) this.handler?.(note, 0, false);
    else if (status === 0xb0) this.ccHandler?.(note, value / 127, (data[0] ?? 0) & 0x0f);
  }
}
