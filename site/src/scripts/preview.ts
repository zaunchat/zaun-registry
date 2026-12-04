// The preview player: steps through a transcript drawn at build time (PreviewPlayer.astro).
// Without this script the whole transcript shows; with it, one step at a time.
//
// - Next, Back and Restart are real buttons; Left and Right arrows step while focus is on them.
//   At either end a button stays focusable and says it is unavailable (aria-disabled).
// - One polite status announces each step in words ("Step 2 of 5. Ping replies: Pong!").
// - A step can hide an earlier one when it plays (a replaced message, a submitted form).
// - The transcript grows above the controls; the focused control stays on screen.
// - Nothing plays by itself. New steps fade in only when motion is welcome (preview.css).

const ROOT = '[data-preview]';

function setup(root: HTMLElement): void {
  if (root.hasAttribute('data-active')) return;
  const steps = [...root.querySelectorAll<HTMLElement>('[data-pv-step]')];
  const controls = root.querySelector<HTMLElement>('[data-pv-controls]');
  const status = root.querySelector<HTMLElement>('[data-pv-status]');
  const count = root.querySelector<HTMLElement>('[data-pv-count]');
  const button = (name: string) => root.querySelector<HTMLButtonElement>(`[data-pv="${name}"]`);
  const back = button('back');
  const next = button('next');
  const restart = button('restart');
  if (!steps.length || !controls || !status || !back || !next || !restart) return;

  const hides = steps.map((s) => (s.dataset.hides === undefined ? -1 : Number(s.dataset.hides)));
  let cur = 0;

  const visible = (i: number): boolean => {
    if (i > cur) return false;
    for (let j = i + 1; j <= cur; j++) if (hides[j] === i) return false;
    return true;
  };

  const enable = (b: HTMLButtonElement, on: boolean) => {
    if (on) b.removeAttribute('aria-disabled');
    else b.setAttribute('aria-disabled', 'true');
  };

  let lastMessage = '';
  function draw(announce: boolean): void {
    steps.forEach((s, i) => {
      const show = visible(i);
      if (show && s.hidden && announce) s.classList.add('pv-enter');
      else if (!show) s.classList.remove('pv-enter');
      s.hidden = !show;
      s.toggleAttribute('data-current', i === cur);
    });
    enable(back!, cur > 0);
    enable(next!, cur < steps.length - 1);
    enable(restart!, cur > 0);
    count!.textContent = `${cur + 1} / ${steps.length}`;
    if (announce) {
      let msg = `Step ${cur + 1} of ${steps.length}. ${steps[cur].dataset.say ?? ''}`;
      if (msg === lastMessage) msg += ' ';
      lastMessage = msg;
      status!.textContent = msg;
    }
  }

  const go = (to: number) => {
    const n = Math.max(0, Math.min(steps.length - 1, to));
    if (n === cur) return;
    cur = n;
    draw(true);
    // The transcript grows above the controls: keep the focused control on screen.
    (document.activeElement instanceof HTMLElement && controls.contains(document.activeElement)
      ? document.activeElement
      : controls
    ).scrollIntoView({ block: 'nearest' });
  };

  controls.addEventListener('click', (e) => {
    const b = (e.target as Element).closest<HTMLButtonElement>('[data-pv]');
    if (!b || b.getAttribute('aria-disabled') === 'true') return;
    if (b === next) go(cur + 1);
    else if (b === back) go(cur - 1);
    else if (b === restart) go(0);
  });
  controls.addEventListener('keydown', (e) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const rtl = getComputedStyle(controls).direction === 'rtl';
    if (e.key === (rtl ? 'ArrowLeft' : 'ArrowRight')) go(cur + 1);
    else if (e.key === (rtl ? 'ArrowRight' : 'ArrowLeft')) go(cur - 1);
    else return;
    e.preventDefault();
  });

  root.setAttribute('data-active', '');
  controls.hidden = false;
  draw(false);
}

for (const root of document.querySelectorAll<HTMLElement>(ROOT)) setup(root);
