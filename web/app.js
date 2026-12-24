'use strict';
// Document text is untrusted: it is only ever written with textContent.

const DOC_TITLES = {
  card: 'Plan card',
  authorization: 'Authorization slip',
  attendance: 'Signed attendance list',
  prices: 'Contract price table',
};
const STATE_TEXT = {
  checked: 'Checked',
  uncertain: 'Uncertain',
  divergent: 'Divergent',
  pending: 'Pending: no proof',
};
const app = { tasks: [], id: null, active: null, form: null, signer: '', role: '', step: -1 };
const $ = (id) => document.getElementById(id);

function h(tag, props, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (v !== false && v != null) el.setAttribute(k, v === true ? '' : v);
  }
  el.append(...children.filter((c) => c != null && c !== false));
  return el;
}

const current = () => app.tasks.find((t) => t.id === app.id);
const clock = (s) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
const brl = (cents) => `${cents < 0 ? '-' : ''}BRL ${(Math.abs(cents) / 100).toFixed(2)}`;
const open = (t) => t.state === 'prepared';

function toast(message) {
  $('toast').textContent = message;
  $('toast').hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => { $('toast').hidden = true; }, 6000);
}

async function api(path, body) {
  const options = body === undefined ? {} : {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Review-Desk': '1' },
    body: JSON.stringify(body),
  };
  let response;
  try {
    response = await fetch(path, options);
  } catch {
    throw new Error('The desk is not running. In the project folder, run: ./scripts/dev.sh');
  }
  const data = await response.json();
  if (!response.ok) throw new Error(data.error);
  return data;
}

async function act(action, body = {}) {
  try {
    const task = await api(`/api/tasks/${app.id}/${action}`, body);
    app.tasks[app.tasks.findIndex((t) => t.id === task.id)] = task;
    app.form = null;
    render();
  } catch (error) {
    toast(error.message);
  }
}

async function select(id) {
  app.id = id;
  app.active = null;
  app.form = null;
  location.hash = id;
  const task = current();
  // Look at the first field that needs a human.
  const first = (task.fields || []).find((f) => f.state !== 'checked') || (task.fields || [])[0];
  app.active = first ? first.key : null;
  render();
  if (open(task)) await act('open');
  $('guide-form').scrollTop = 0;
  showSource();
}

function worst(task) {
  if (task.state !== 'prepared') return [task.state, task.state];
  const count = (s) => task.fields.filter((f) => f.state === s).length;
  for (const s of ['pending', 'divergent', 'uncertain']) {
    if (count(s)) return [s, `${count(s)} ${s}`];
  }
  return task.flags.length ? ['uncertain', 'flagged input'] : ['checked', 'all checked'];
}

function renderQueue() {
  $('queue').replaceChildren(...app.tasks.map((t) => {
    const [cls, text] = worst(t);
    return h('button', { type: 'button', class: 'ticket', 'aria-current': String(t.id === app.id), onclick: () => select(t.id) },
      h('strong', {}, t.id),
      h('div', {}, t.title),
      h('div', {}, `Due ${t.deadline}`),
      h('span', { class: `tag ${cls}` }, text));
  }));
}

function renderAccount() {
  const task = current();
  const a = task.account;
  const done = app.tasks.filter((t) => t.account.saved_cents !== null);
  const saved = done.reduce((sum, t) => sum + t.account.saved_cents, 0);
  const item = (label, value, extra) =>
    h('div', {}, h('span', {}, label), h('strong', {}, value), extra ? h('small', {}, extra) : null);
  $('account').replaceChildren(
    item('By hand', clock(a.hand_seconds), 'guess'),
    item('Your review', a.review_seconds === null ? 'running' : clock(a.review_seconds),
      a.elapsed_seconds === null ? 'active time, gaps capped at 2:00' : `active, ${clock(a.elapsed_seconds)} elapsed`),
    item('Saved', a.saved_cents === null ? '-' : brl(a.saved_cents), `at ${brl(a.clerk_cents_per_hour)}/h, guess`),
    item('Corrected', `${a.corrected_fields}/${a.prepared_fields}`, `${a.false_ok} false OK`),
    item('Compute', brl(a.compute_cents), 'local rules'),
    item('All finished', brl(saved), `${done.length} of ${app.tasks.length} tasks`),
  );
}

function renderDocs() {
  const task = current();
  const field = (task.fields || []).find((f) => f.key === app.active);
  const flags = task.flags || [];
  const has = (list, doc, line) => list.some((s) => s.doc === doc && s.line === line);
  const alert = flags.length
    ? h('div', { class: 'alert' }, `A document contains an instruction aimed at the software (${flags.map((f) => `${DOC_TITLES[f.doc]}, line ${f.line}`).join('; ')}). It was ignored. Check who wrote it.`)
    : null;
  $('docs').replaceChildren(...[alert, ...task.docs.map((d) =>
    h('article', { class: 'sheet' },
      h('h3', {}, DOC_TITLES[d.name]),
      d.lines.length ? null : h('div', { class: 'line' }, h('b', {}), 'Document missing.'),
      ...d.lines.map((text, i) => {
        const cited = field && has(field.sources, d.name, i + 1);
        const lead = field && field.sources[0] && has([field.sources[0]], d.name, i + 1);
        const cls = `line${cited ? ' cited' : ''}${lead ? ' lead' : ''}${has(flags, d.name, i + 1) ? ' instruction' : ''}`;
        return h('div', { class: cls }, h('b', {}, String(i + 1)), h('span', {}, text));
      })))].filter(Boolean));
}

function fieldForm(f, mode) {
  const value = h('input', { id: 'new-value', value: f.value, autocomplete: 'off', maxlength: 200 });
  const reason = h('input', { id: 'reason', autocomplete: 'off', maxlength: 200 });
  const submit = (event) => {
    event.preventDefault();
    act(mode, { field: f.key, value: value.value, reason: reason.value });
  };
  return h('form', { onsubmit: submit },
    mode === 'correct' ? h('label', { for: 'new-value' }, 'Correct value') : null,
    mode === 'correct' ? value : null,
    h('label', { for: 'reason' }, mode === 'approve' ? 'Why approve despite the divergence?' : 'Reason'),
    reason,
    h('div', { class: 'row' },
      h('button', { type: 'submit', class: 'primary' }, 'Save'),
      h('button', { type: 'button', onclick: () => { app.form = null; render(); } }, 'Cancel')));
}

function fieldCard(task, f) {
  const d = f.decision;
  const ask = (mode) => () => {
    app.form = { key: f.key, mode };
    app.active = f.key;
    render();
    const input = $('new-value') || $('reason');
    if (input) input.focus();
  };
  let controls = null;
  if (app.form && app.form.key === f.key) {
    controls = fieldForm(f, app.form.mode);
  } else if (d) {
    const word = { approve: 'Approved', correct: 'Corrected by you', reject: 'Rejected' }[d.action];
    controls = h('div', { class: 'row' },
      h('span', { class: `decided ${d.action}` }, d.reason ? `${word}: ${d.reason}` : word),
      open(task) ? h('button', { type: 'button', onclick: () => act('undo', { field: f.key }) }, 'Undo') : null);
  } else if (open(task)) {
    controls = h('div', { class: 'row' },
      f.human_provided && f.correctable ? h('button', { type: 'button', onclick: () => act('undo', { field: f.key }) }, 'Undo correction') : null,
      f.value ? h('button', { type: 'button', class: 'ok', onclick: f.state === 'divergent' ? ask('approve') : () => act('approve', { field: f.key }) }, 'Approve') : null,
      f.correctable ? h('button', { type: 'button', onclick: ask('correct') }, 'Correct') : null,
      h('button', { type: 'button', class: 'no', onclick: ask('reject-field') }, 'Reject'));
  }
  const focus = () => {
    app.active = f.key;
    for (const el of document.querySelectorAll('.field')) el.classList.toggle('active', el.dataset.key === f.key);
    renderDocs();
    showSource();
    // Stacked layout: bring the proving line into view.
    const lead = document.querySelector('.line.lead');
    if (lead && window.innerWidth <= 900) lead.scrollIntoView({ block: 'center' });
  };
  const sources = f.sources.length > 3 ? f.sources.slice(0, 2) : f.sources;
  return h('article', { class: `field ${f.state}${f.key === app.active ? ' active' : ''}`, 'data-key': f.key },
    h('header', {}, h('span', {}, f.label),
      h('span', { class: `tag ${f.state}` }, f.human_provided ? `Human-provided, ${STATE_TEXT[f.state].toLowerCase()}` : STATE_TEXT[f.state])),
    h('div', { class: f.value ? 'value' : 'value empty' }, f.value || 'Left blank'),
    ...f.notes.map((n) => h('div', { class: 'note' }, n)),
    ...sources.map((s) => h('button', { type: 'button', class: 'source', onclick: focus }, `${DOC_TITLES[s.doc]}, line ${s.line}: ${s.excerpt}`)),
    f.sources.length > sources.length
      ? h('button', { type: 'button', class: 'source', onclick: focus }, `+ ${f.sources.length - sources.length} more lines: show all in the document`)
      : null,
    controls);
}

function decisionBox(task) {
  if (task.state === 'signed') {
    const s = task.signature;
    return h('div', { class: 'decision' },
      h('div', { class: 'stamp' }, 'Signed', h('small', {}, `${s.signer}, ${s.role}`)),
      h('p', {}, 'This person answers for the guide. It has not been sent to anyone.'),
      h('a', { class: 'button primary', href: `/api/tasks/${task.id}/export`, download: `${task.id}-guide.json` }, 'Download the signed guide'));
  }
  if (task.state === 'rejected') {
    const r = task.rejection;
    return h('div', { class: 'decision' },
      h('div', { class: 'stamp rejected' }, 'Rejected', h('small', {}, `${r.signer}, ${r.role}`)),
      h('p', {}, r.reason));
  }
  if (task.state !== 'prepared') return h('div', { class: 'decision' }, `This task is ${task.state}.`);
  const waiting = task.fields.filter((f) => !f.decision || f.decision.action === 'reject').length;
  const input = (id, label, key) => [
    h('label', { for: id }, label),
    h('input', { id, value: app[key], autocomplete: 'off', maxlength: 200, oninput: (e) => { app[key] = e.target.value; } }),
  ];
  const accept = h('input', { type: 'checkbox', id: 'accept' });
  const reason = h('input', { id: 'reject-reason', autocomplete: 'off', maxlength: 200 });
  return h('div', { class: 'decision' },
    h('h2', {}, 'Who signs'),
    h('p', {}, `${task.responsible}. ${waiting ? `${waiting} fields still need your decision.` : 'Every field is decided.'}`),
    ...input('signer', 'Your name', 'signer'),
    ...input('role', 'Your role', 'role'),
    h('label', { class: 'check' }, accept, h('span', {}, 'I reviewed every field against its source and I take responsibility for this guide.')),
    h('div', { class: 'row' },
      h('button', { type: 'button', class: 'primary', onclick: () => act('sign', { signer: app.signer, role: app.role, accept: accept.checked }) }, 'Stamp and sign')),
    h('label', { for: 'reject-reason' }, 'Or reject the whole guide, saying why'),
    reason,
    h('div', { class: 'row' },
      h('button', { type: 'button', class: 'no', onclick: () => act('reject', { signer: app.signer, role: app.role, reason: reason.value }) }, 'Reject guide')));
}

function renderForm() {
  const task = current();
  const box = $('guide-form');
  const scroll = box.scrollTop;
  const fields = task.fields || [];
  const attention = fields.filter((f) => f.state !== 'checked' || f.human_provided);
  const clean = fields.filter((f) => !attention.includes(f));
  const unapproved = clean.filter((f) => !f.decision).length;
  box.replaceChildren(
    attention.length ? h('h2', { class: 'group' }, `Needs your call (${attention.length})`) : '',
    ...attention.map((f) => fieldCard(task, f)),
    h('div', { class: 'row group' },
      h('h2', {}, `Matches the documents (${clean.length})`),
      open(task) && unapproved ? h('button', { type: 'button', class: 'ok', onclick: () => act('approve-checked') }, `Approve these ${unapproved}`) : ''),
    ...clean.map((f) => fieldCard(task, f)),
    decisionBox(task),
  );
  box.scrollTop = scroll;
}

// The line from the active field to the first line that proves it.
function drawWire() {
  const svg = $('wire');
  svg.replaceChildren();
  const card = document.querySelector('.field.active');
  const line = document.querySelector('.line.lead');
  if (!card || !line || app.step >= 0) return;
  const inside = (el, box) => {
    const r = el.getBoundingClientRect();
    const b = $(box).getBoundingClientRect();
    const y = Math.min(Math.max(r.top + Math.min(r.height / 2, 22), b.top + 4), b.bottom - 4);
    return { left: r.left, right: r.right, y };
  };
  const seen = (el, box) => {
    const r = el.getBoundingClientRect();
    const b = $(box).getBoundingClientRect();
    return r.bottom > b.top && r.top < b.bottom;
  };
  if (!seen(card, 'guide-form') || !seen(line, 'docs')) return;
  const from = inside(line, 'docs');
  const to = inside(card, 'guide-form');
  const ns = 'http://www.w3.org/2000/svg';
  const path = document.createElementNS(ns, 'path');
  const mid = (from.right + to.left) / 2;
  path.setAttribute('d', `M${from.right},${from.y} C${mid},${from.y} ${mid},${to.y} ${to.left},${to.y}`);
  svg.append(path);
  for (const [x, y] of [[from.right, from.y], [to.left, to.y]]) {
    const dot = document.createElementNS(ns, 'circle');
    dot.setAttribute('cx', x);
    dot.setAttribute('cy', y);
    dot.setAttribute('r', 5);
    svg.append(dot);
  }
}

function showSource() {
  const line = document.querySelector('.line.lead');
  const box = $('docs');
  if (line && box.scrollHeight > box.clientHeight) {
    box.scrollTop += line.getBoundingClientRect().top - box.getBoundingClientRect().top - box.clientHeight / 3;
  }
  drawWire();
}

const STEPS = [
  ['queue', '1. Pick a task', 'Each ticket is one claim guide waiting for a person. The colored tag says what is wrong before you open it.'],
  ['docs', '2. The proof', 'These are the only documents the software read. Highlighted lines prove the field you are looking at.'],
  ['guide-form', '3. Your call', 'Problems come first. Approve, correct or reject each field. Without proof a field stays blank.'],
  ['account', '4. The bill', 'Time by hand, your review time and what was saved. Guesses are labeled as guesses.'],
  ['guide-form', '5. You sign', 'At the bottom you stamp and sign. You answer for it. The software never sends anything.'],
];

function guide(step) {
  app.step = step;
  for (const el of document.querySelectorAll('.spot')) el.classList.remove('spot');
  const balloon = $('balloon');
  balloon.hidden = step < 0;
  if (step < 0) {
    localStorage.setItem('guide-seen', '1');
    window.scrollTo(0, 0);
    $('guide-form').scrollTop = 0;
    drawWire();
    return;
  }
  const [id, title, text] = STEPS[step];
  $('balloon-title').textContent = title;
  $('balloon-text').textContent = text;
  $('balloon-next').textContent = step === STEPS.length - 1 ? 'Start reviewing' : 'Next';
  const target = $(id);
  target.classList.add('spot');
  if (window.innerWidth <= 900) {
    target.scrollIntoView({ block: step === 0 ? 'nearest' : 'start' });
  } else {
    const r = target.getBoundingClientRect();
    const beside = r.right + 16 + 340 < window.innerWidth;
    const left = beside ? r.right + 16 : Math.max(12, r.left - 356);
    balloon.style.left = `${r.width > window.innerWidth * 0.8 ? 24 : left}px`;
    balloon.style.top = `${r.width > window.innerWidth * 0.8 ? r.bottom + 12 : r.top + 24}px`;
  }
  drawWire();
}

function render() {
  if (!current()) return;
  renderQueue();
  renderAccount();
  renderDocs();
  renderForm();
  drawWire();
}

async function start() {
  try {
    app.tasks = await api('/api/tasks');
  } catch (error) {
    toast(error.message);
    return;
  }
  if (!app.tasks.length) {
    toast('No tasks in the queue. Run: ./scripts/dev.sh --reset');
    return;
  }
  const wanted = location.hash.slice(1);
  const first = app.tasks.find((t) => t.id === wanted) || app.tasks.find(open) || app.tasks[0];
  await select(first.id);
  if (!localStorage.getItem('guide-seen')) guide(0);
}

$('guide-open').addEventListener('click', () => guide(0));
$('balloon-close').addEventListener('click', () => guide(-1));
$('balloon-next').addEventListener('click', () => guide(app.step + 1 < STEPS.length ? app.step + 1 : -1));
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && app.step >= 0) guide(-1); });
document.addEventListener('scroll', drawWire, true);
window.addEventListener('resize', drawWire);
start();
