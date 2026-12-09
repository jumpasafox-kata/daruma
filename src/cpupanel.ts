// The Load panel: a relative per-track CPU estimate, the real master headroom,
// and the Freeze/Unfreeze controls beside each track.

import { estimateCpu, masterHeadroom, type TrackCpu } from './cpu';
import type { Song } from './song';

export interface CpuHost {
  song(): Song;
  freeze(track: number): Promise<boolean>;
  unfreeze(track: number): void;
  canFreeze(): boolean;
}

export class CpuPanel {
  private readonly root: HTMLElement;
  private peak = 0;
  private busy = false;

  constructor(private readonly host: CpuHost) {
    const root = document.getElementById('cpu-panel');
    if (!root) throw new Error('cpu-panel is missing from index.html');
    this.root = root;
    this.root.addEventListener('click', (event) => {
      const button = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>('button[data-freeze]');
      if (!button || button.disabled) return;
      const index = Number(button.dataset.freeze);
      if (!Number.isInteger(index)) return;
      if (button.dataset.frozen === '1') {
        this.host.unfreeze(index);
        this.render();
        return;
      }
      if (this.busy || !this.host.canFreeze()) return;
      this.busy = true;
      this.render();
      void this.host.freeze(index).then((ok) => {
        this.busy = false;
        this.render();
        return ok;
      });
    });
    this.render();
  }

  /** The master peak from the meter stream, in linear 0..1. */
  setPeak(peak: number): void {
    this.peak = Number.isFinite(peak) ? Math.max(0, peak) : 0;
    this.updateHeadroom();
  }

  render(): void {
    const report = estimateCpu(this.host.song());
    const canFreeze = this.host.canFreeze();
    const totalClass = report.total >= 100 ? ' over' : report.total >= 70 ? ' hot' : '';
    this.root.innerHTML = `
      <div class="cpu-headroom">
        <div class="cpu-headroom-top"><span>MASTER HEADROOM</span><b data-cpu-db>—</b></div>
        <div class="cpu-meter"><i data-cpu-bar></i></div>
        <p class="cpu-note">Actual output peak. Track load is relative.</p>
      </div>
      <div class="cpu-total${totalClass}">
        <span>Track load</span><b>${report.total.toFixed(1)}%</b>
      </div>
      <div class="cpu-tracks">
        ${report.tracks.map((track) => this.trackHtml(track, canFreeze)).join('')}
      </div>
    `;
    this.updateHeadroom();
  }

  private trackHtml(track: TrackCpu, canFreeze: boolean): string {
    const frozen = track.frozen;
    const freezeLabel = frozen ? 'Unfreeze' : this.busy ? 'Freezing…' : 'Freeze';
    const disabled = frozen ? false : this.busy || !canFreeze;
    const why = frozen
      ? 'Remove the frozen clip and restore the track'
      : canFreeze
        ? 'Commit this track to audio on a free audio lane'
        : 'Start the audio host to freeze a track';
    const bar = Math.max(2, Math.min(100, track.percent));
    return `
      <div class="cpu-track${frozen ? ' frozen' : ''}${track.muted ? ' muted' : ''}">
        <div class="cpu-track-top">
          <span class="cpu-track-name"><span class="cpu-num">${String(track.index + 1).padStart(2, '0')}</span>${escapeHtml(track.name)}${frozen ? ' <em>frozen</em>' : ''}</span>
          <button type="button" class="cpu-freeze" data-freeze="${track.index}" data-frozen="${frozen ? '1' : '0'}"${disabled ? ' disabled' : ''} title="${escapeHtml(why)}">${freezeLabel}</button>
        </div>
        <div class="cpu-track-load"><span class="cpu-bar"><i style="width:${bar}%"></i></span><b>${track.percent.toFixed(1)}%</b></div>
        <div class="cpu-detail">${escapeHtml(track.detail)}</div>
      </div>
    `;
  }

  private updateHeadroom(): void {
    const dbEl = this.root.querySelector<HTMLElement>('[data-cpu-db]');
    const barEl = this.root.querySelector<HTMLElement>('[data-cpu-bar]');
    if (!dbEl || !barEl) return;
    const info = masterHeadroom(this.peak);
    if (!Number.isFinite(info.db)) {
      dbEl.textContent = '— dB';
      dbEl.title = 'No signal yet';
    } else if (info.clip) {
      dbEl.textContent = 'CLIP';
      dbEl.title = 'Master output is at or over 0 dBFS';
    } else {
      dbEl.textContent = `${(-info.db).toFixed(1)} dB`;
      dbEl.title = `Master peak ${info.db.toFixed(1)} dBFS`;
    }
    dbEl.classList.toggle('clip', info.clip);
    dbEl.classList.toggle('hot', !info.clip && info.db > -3);
    barEl.style.width = `${Math.max(0, Math.min(100, info.percent))}%`;
    barEl.classList.toggle('clip', info.clip);
    barEl.classList.toggle('hot', !info.clip && info.db > -3);
  }
}

function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (ch) => {
    switch (ch) {
      case '&':
        return '&amp;';
      case '<':
        return '&lt;';
      case '>':
        return '&gt;';
      case '"':
        return '&quot;';
      default:
        return '&#39;';
    }
  });
}
