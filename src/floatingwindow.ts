// Shared window chrome for floating pickers such as Chordomat and Snail Keys:
// a titlebar that drags the panel around inside the viewport, remembers where
// it was left, and closes the panel from a button at the top.

/** The shared window chrome for Chordomat and Snail Keys. */
export interface FloatingPanelFrame {
  /** Put the panel at its saved place, or under the button that opened it. */
  place(anchor: HTMLElement): void;
  /** End an active titlebar drag, so closing mid-gesture leaves no state behind. */
  cancelDrag(): void;
}

/**
 * Give a floating picker its own titlebar: drag it around inside the viewport,
 * remember where it was left, and close it from the button at the top. Both
 * Chordomat and Snail Keys share this frame.
 */
export function addFloatingTitlebar(
  el: HTMLElement,
  title: string,
  close: () => void,
  storageKey: string,
): FloatingPanelFrame {
  const bar = document.createElement('div');
  bar.className = 'cw-titlebar';
  const label = document.createElement('span');
  label.className = 'cw-title';
  label.textContent = title;
  const closeBtn = document.createElement('button');
  closeBtn.type = 'button';
  closeBtn.className = 'cw-close';
  closeBtn.textContent = '×';
  closeBtn.title = 'Close';
  closeBtn.setAttribute('aria-label', 'Close');
  closeBtn.addEventListener('click', (e) => {
    e.preventDefault();
    e.stopPropagation();
    close();
  });
  bar.append(label, closeBtn);
  el.prepend(bar);

  const setPos = (left: number, top: number): void => {
    const w = el.offsetWidth || 772;
    const h = el.offsetHeight || 560;
    const gap = 8;
    const maxLeft = Math.max(gap, window.innerWidth - w - gap);
    const maxTop = Math.max(gap, window.innerHeight - h - gap);
    const x = Math.max(gap, Math.min(left, maxLeft));
    const y = Math.max(gap, Math.min(top, maxTop));
    el.style.left = `${x}px`;
    el.style.top = `${y}px`;
  };
  const save = (): void => {
    const left = Number.parseFloat(el.style.left);
    const top = Number.parseFloat(el.style.top);
    if (!Number.isFinite(left) || !Number.isFinite(top)) return;
    try {
      localStorage.setItem(storageKey, JSON.stringify({ left, top }));
    } catch {
      // Storage may be unavailable; the panel still moves while it is open.
    }
  };

  let drag: { id: number; dx: number; dy: number } | null = null;
  const endDrag = (e?: PointerEvent): void => {
    if (!drag) return;
    const id = e?.pointerId ?? drag.id;
    drag = null;
    bar.classList.remove('dragging');
    try {
      bar.releasePointerCapture(id);
    } catch {
      // Pointer capture may already be gone.
    }
    save();
  };

  bar.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    if (e.target instanceof Element && e.target.closest('button')) return;
    const r = el.getBoundingClientRect();
    drag = { id: e.pointerId, dx: e.clientX - r.left, dy: e.clientY - r.top };
    bar.classList.add('dragging');
    try {
      bar.setPointerCapture(e.pointerId);
    } catch {
      // Without capture the drag still ends on pointerup over the bar.
    }
    e.preventDefault();
  });
  bar.addEventListener('pointermove', (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    setPos(e.clientX - drag.dx, e.clientY - drag.dy);
    e.preventDefault();
  });
  const finish = (e: PointerEvent): void => {
    if (drag && e.pointerId === drag.id) endDrag(e);
  };
  bar.addEventListener('pointerup', finish);
  bar.addEventListener('pointercancel', finish);
  bar.addEventListener('lostpointercapture', () => {
    if (drag) endDrag();
  });

  window.addEventListener('resize', () => {
    if (el.classList.contains('hidden')) return;
    const left = Number.parseFloat(el.style.left);
    const top = Number.parseFloat(el.style.top);
    if (Number.isFinite(left) && Number.isFinite(top)) setPos(left, top);
  });

  const place = (anchor: HTMLElement): void => {
    let pos: [number, number] | null = null;
    try {
      const raw = localStorage.getItem(storageKey);
      if (raw) {
        const saved = JSON.parse(raw) as { left?: unknown; top?: unknown };
        if (
          typeof saved.left === 'number' &&
          Number.isFinite(saved.left) &&
          typeof saved.top === 'number' &&
          Number.isFinite(saved.top)
        ) {
          pos = [saved.left, saved.top];
        }
      }
    } catch {
      pos = null;
    }
    if (!pos) {
      const r = anchor.getBoundingClientRect();
      const w = el.offsetWidth || 772;
      const h = el.offsetHeight || 560;
      const gap = 8;
      pos = [
        Math.max(gap, Math.min(r.left, window.innerWidth - w - gap)),
        Math.max(gap, Math.min(r.bottom + 6, window.innerHeight - h - gap)),
      ];
    }
    setPos(pos[0], pos[1]);
  };

  return { place, cancelDrag: () => endDrag() };
}
