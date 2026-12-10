'use strict';

const $ = (id) => document.getElementById(id);
const T = window.__TAURI__;
const invoke = T.core.invoke;

// All file work happens in Rust (src-tauri/src). This is the bridge to it.
const api = {
  load: () => invoke('load_contacts'),
  save: (contacts) => invoke('save_contacts', { contacts }),
  async exportAs(format) {
    const defaultPath = await invoke('default_export_path', { format, date: today() });
    const path = await T.dialog.save({
      title: format === 'xlsx' ? 'Export to Excel' : 'Export to CSV',
      defaultPath,
      filters: [format === 'xlsx' ? { name: 'Excel', extensions: ['xlsx'] } : { name: 'CSV', extensions: ['csv'] }],
    });
    if (!path) return { canceled: true };
    return { canceled: false, ...(await invoke('export_contacts', { format, path })) };
  },
  reveal: (path) => invoke('reveal', { path: path || null }),
  getTheme: () => invoke('get_theme'),
  setTheme: (theme) => invoke('set_theme', { theme }),
  confirm: ({ message, detail, ok }) =>
    T.dialog.ask(detail || message, { title: detail ? message : 'Simple CRM', kind: 'warning', okLabel: ok || 'OK', cancelLabel: 'Cancel' }),
  onMenu: (fn) => T.event.listen('menu', (e) => fn(e.payload)),
};

const state = {
  contacts: [],
  query: '',
  editingId: null,
  snapshot: '',
  theme: 'system',
};

const isMac = /Mac/i.test(navigator.platform || navigator.userAgent);
document.body.classList.add(isMac ? 'mac' : 'other');

// ---------- Helpers ----------

function today() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function formatDate(iso) {
  if (!iso) return '';
  const [y, m, d] = iso.split('-').map(Number);
  const date = new Date(y, m - 1, d);
  const sameYear = y === new Date().getFullYear();
  return date.toLocaleDateString(undefined, { month: 'short', day: 'numeric', ...(sameYear ? {} : { year: 'numeric' }) });
}

function cleanError(err) {
  return String(err?.message || err).replace(/^Error invoking remote method '[^']+': (Error: )?/, '');
}

function newId() {
  return `c_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 8)}`;
}

function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v == null || v === false) continue;
    if (k === 'class') node.className = v;
    else node.setAttribute(k, v);
  }
  for (const c of children) if (c != null) node.append(c);
  return node;
}

// Wraps matching text in <mark> without using innerHTML (safe for any input).
function highlight(text, query) {
  const frag = document.createDocumentFragment();
  if (!query || !text) {
    frag.append(text || '');
    return frag;
  }
  const lower = text.toLowerCase();
  let i = 0;
  let hit = lower.indexOf(query, i);
  while (hit !== -1) {
    frag.append(text.slice(i, hit), el('mark', {}, text.slice(hit, hit + query.length)));
    i = hit + query.length;
    hit = lower.indexOf(query, i);
  }
  frag.append(text.slice(i));
  return frag;
}

function matches(c, q) {
  if (!q) return true;
  const hay = [c.name, c.company, c.email, c.phone, c.status, c.notes].join('\n').toLowerCase();
  if (hay.includes(q)) return true;
  const digits = q.replace(/\D/g, '');
  return digits.length >= 3 && (c.phone || '').replace(/\D/g, '').includes(digits);
}

function sorted(list) {
  return [...list].sort((a, b) => (b.date || '').localeCompare(a.date || '') || (b.createdAt || '').localeCompare(a.createdAt || ''));
}

// ---------- Toast ----------

let toastTimer = null;
function toast(text, { error = false, action = null, onAction = null } = {}) {
  const t = $('toast');
  $('toastText').textContent = text;
  t.classList.toggle('error', error);
  const btn = $('toastAction');
  btn.hidden = !action;
  btn.textContent = action || '';
  btn.onclick = onAction;
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (t.hidden = true), error ? 7000 : 3500);
}

// ---------- Render ----------

function render() {
  const total = state.contacts.length;
  $('count').textContent = total === 1 ? '1 contact' : `${total} contacts`;

  const q = state.query.trim().toLowerCase();
  const visible = sorted(state.contacts).filter((c) => matches(c, q));

  $('empty').hidden = total !== 0;
  $('noMatch').hidden = !(total > 0 && visible.length === 0);
  $('noMatchText').textContent = `Nothing found for “${state.query.trim()}”.`;
  $('table').hidden = visible.length === 0;
  $('exportXlsx').disabled = total === 0;
  $('exportCsv').disabled = total === 0;

  const t = today();
  const rows = visible.map((c) => {
    let followClass = 'muted';
    let followText = formatDate(c.followUp);
    if (c.followUp && c.followUp < t) followClass = 'due-overdue';
    else if (c.followUp === t) {
      followClass = 'due-today';
      followText = 'Today';
    }

    const tr = el(
      'tr',
      { tabindex: '0', 'data-id': c.id, title: c.notes ? c.notes.slice(0, 300) : null },
      el(
        'td',
        { class: 'c-name' },
        el('div', { class: 'name' }, highlight(c.name, q)),
        c.company ? el('div', { class: 'sub' }, highlight(c.company, q)) : null
      ),
      el('td', { class: 'c-email' }, highlight(c.email, q)),
      el('td', { class: 'c-phone' }, highlight(c.phone, q)),
      el('td', { class: 'c-status' }, c.status ? el('span', { class: `pill ${c.status}` }, c.status) : ''),
      el('td', { class: `c-follow ${followClass}` }, followText),
      el('td', { class: 'c-date muted' }, formatDate(c.date))
    );
    return tr;
  });
  $('rows').replaceChildren(...rows);
}

// ---------- Save ----------

async function persist(message) {
  try {
    await api.save(state.contacts);
    render();
    if (message) toast(message);
    return true;
  } catch (err) {
    toast(`Could not save. ${cleanError(err)}`, { error: true });
    return false;
  }
}

// ---------- Form ----------

const form = $('form');
const dialog = $('dialog');

function formValues() {
  const data = {};
  for (const name of ['name', 'company', 'email', 'phone', 'status', 'followUp', 'date', 'notes']) {
    data[name] = form.elements[name].value.trim();
  }
  return data;
}

function openForm(contact = null) {
  state.editingId = contact ? contact.id : null;
  $('formTitle').textContent = contact ? 'Edit contact' : 'New contact';
  $('deleteBtn').hidden = !contact;
  const c = contact || { date: today() };
  for (const name of ['name', 'company', 'email', 'phone', 'status', 'followUp', 'date', 'notes']) {
    form.elements[name].value = c[name] || '';
  }
  setError('name', false);
  setError('email', false);
  state.snapshot = JSON.stringify(formValues());
  dialog.showModal();
  form.elements.name.focus();
}

function setError(field, show) {
  $(`${field}Error`).hidden = !show;
  form.elements[field].setAttribute('aria-invalid', show ? 'true' : 'false');
}

async function closeForm(force = false) {
  const dirty = JSON.stringify(formValues()) !== state.snapshot;
  if (!force && dirty) {
    const ok = await api.confirm({ message: 'Discard your changes?', ok: 'Discard' });
    if (!ok) return;
  }
  dialog.close();
  state.editingId = null;
}

async function submitForm() {
  const v = formValues();
  const nameBad = !v.name;
  const emailBad = !!v.email && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v.email);
  setError('name', nameBad);
  setError('email', emailBad);
  if (nameBad) return form.elements.name.focus();
  if (emailBad) return form.elements.email.focus();

  const now = new Date().toISOString();
  let message;
  if (state.editingId) {
    const i = state.contacts.findIndex((c) => c.id === state.editingId);
    if (i === -1) return closeForm(true);
    state.contacts[i] = { ...state.contacts[i], ...v, updatedAt: now };
    message = 'Changes saved';
  } else {
    state.contacts.push({ id: newId(), ...v, date: v.date || today(), createdAt: now, updatedAt: now });
    message = `${v.name} added`;
  }
  if (await persist(message)) closeForm(true);
}

async function deleteContact(id) {
  const c = state.contacts.find((x) => x.id === id);
  if (!c) return false;
  const ok = await api.confirm({
    message: `Delete ${c.name}?`,
    detail: 'This removes the contact from this computer. You cannot undo it.',
    ok: 'Delete',
  });
  if (!ok) return false;
  const before = state.contacts;
  state.contacts = state.contacts.filter((x) => x.id !== c.id);
  if (await persist(`${c.name} deleted`)) return true;
  state.contacts = before;
  return false;
}

async function deleteCurrent() {
  if (await deleteContact(state.editingId)) closeForm(true);
}

// ---------- Right-click menu ----------

const ctx = $('ctxMenu');
let ctxId = null;

function openContextMenu(id, x, y) {
  ctxId = id;
  ctx.hidden = false;
  const { offsetWidth: w, offsetHeight: h } = ctx;
  ctx.style.left = `${Math.min(x, window.innerWidth - w - 8)}px`;
  ctx.style.top = `${Math.min(y, window.innerHeight - h - 8)}px`;
  document.querySelectorAll('#rows tr.active').forEach((r) => r.classList.remove('active'));
  document.querySelector(`#rows tr[data-id="${CSS.escape(id)}"]`)?.classList.add('active');
  ctx.querySelector('button').focus();
}

function closeContextMenu() {
  if (ctx.hidden) return;
  ctx.hidden = true;
  document.querySelectorAll('#rows tr.active').forEach((r) => r.classList.remove('active'));
}

ctx.addEventListener('click', async (e) => {
  const action = e.target.closest('button')?.dataset.action;
  const id = ctxId;
  closeContextMenu();
  if (action === 'edit') openForm(state.contacts.find((c) => c.id === id));
  else if (action === 'delete') await deleteContact(id);
});
ctx.addEventListener('keydown', (e) => {
  const items = [...ctx.querySelectorAll('button')];
  const i = items.indexOf(document.activeElement);
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    items[(i + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length].focus();
  } else if (e.key === 'Escape') {
    closeContextMenu();
  }
});
document.addEventListener('mousedown', (e) => {
  if (!ctx.contains(e.target)) closeContextMenu();
});
window.addEventListener('blur', closeContextMenu);
window.addEventListener('resize', closeContextMenu);
$('main').addEventListener('scroll', closeContextMenu);

// Right-click a contact: Edit / Delete. Text fields keep the normal copy/paste menu.
document.addEventListener('contextmenu', (e) => {
  const tr = e.target.closest('#rows tr[data-id]');
  if (tr) {
    e.preventDefault();
    openContextMenu(tr.dataset.id, e.clientX, e.clientY);
    return;
  }
  const editable = e.target.closest('input, textarea, [contenteditable="true"]');
  if (!editable && !String(window.getSelection())) e.preventDefault();
});

// ---------- Updates ----------

const updateBar = $('updateBar');
let pendingUpdate = null;

async function checkForUpdates({ manual = false } = {}) {
  try {
    const update = await T.updater.check();
    if (!update) {
      if (manual) toast(`You have the latest version (${await T.app.getVersion()}).`);
      return;
    }
    pendingUpdate = update;
    $('updateText').textContent = `Version ${update.version} is ready to install.`;
    $('updateBtn').disabled = false;
    $('updateBtn').textContent = 'Update now';
    updateBar.hidden = false;
  } catch (err) {
    if (manual) toast(`Could not check for updates. ${cleanError(err)}`, { error: true });
  }
}

async function installUpdate() {
  if (!pendingUpdate) return;
  const btn = $('updateBtn');
  btn.disabled = true;
  let total = 0;
  let done = 0;
  try {
    await pendingUpdate.downloadAndInstall((ev) => {
      if (ev.event === 'Started') total = ev.data.contentLength || 0;
      if (ev.event === 'Progress') {
        done += ev.data.chunkLength;
        btn.textContent = total ? `Downloading ${Math.round((done / total) * 100)}%` : 'Downloading…';
      }
      if (ev.event === 'Finished') btn.textContent = 'Installing…';
    });
    btn.textContent = 'Restarting…';
    await T.process.relaunch();
  } catch (err) {
    btn.disabled = false;
    btn.textContent = 'Try again';
    toast(`Update failed. ${cleanError(err)}`, { error: true });
  }
}

$('updateBtn').addEventListener('click', installUpdate);
$('updateLater').addEventListener('click', () => (updateBar.hidden = true));

// ---------- Export ----------

async function exportAs(format) {
  if (!state.contacts.length) return toast('There are no contacts to export yet.');
  try {
    const res = await api.exportAs(format);
    if (res.canceled) return;
    const n = res.count === 1 ? '1 contact' : `${res.count} contacts`;
    toast(`Exported ${n} to ${res.file.split(/[\\/]/).pop()}`, { action: 'Show file', onAction: () => api.reveal(res.file) });
  } catch (err) {
    toast(`Export failed. ${cleanError(err)}`, { error: true });
  }
}

// ---------- Theme ----------

const darkQuery = window.matchMedia('(prefers-color-scheme: dark)');

function showTheme(theme) {
  state.theme = theme;
  const dark = theme === 'dark' || (theme === 'system' && darkQuery.matches);
  document.documentElement.dataset.scheme = dark ? 'dark' : 'light';
  for (const b of document.querySelectorAll('.theme button')) {
    b.setAttribute('aria-checked', String(b.dataset.theme === theme));
  }
}
// "Auto": follow the Mac when it switches between light and dark.
darkQuery.addEventListener('change', () => showTheme(state.theme));

// ---------- Events ----------

$('addBtn').addEventListener('click', () => openForm());
$('emptyAdd').addEventListener('click', () => openForm());
$('exportXlsx').addEventListener('click', () => exportAs('xlsx'));
$('exportCsv').addEventListener('click', () => exportAs('csv'));
$('cancelBtn').addEventListener('click', () => closeForm());
$('deleteBtn').addEventListener('click', deleteCurrent);

$('search').addEventListener('input', (e) => {
  state.query = e.target.value;
  render();
});
$('search').addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    e.target.value = '';
    state.query = '';
    render();
  }
});

$('rows').addEventListener('click', (e) => {
  const tr = e.target.closest('tr[data-id]');
  if (tr) openForm(state.contacts.find((c) => c.id === tr.dataset.id));
});
$('rows').addEventListener('keydown', (e) => {
  const tr = e.target.closest('tr[data-id]');
  if (!tr) return;
  if (e.key === 'Enter' || e.key === ' ') {
    e.preventDefault();
    openForm(state.contacts.find((c) => c.id === tr.dataset.id));
  } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    (e.key === 'ArrowDown' ? tr.nextElementSibling : tr.previousElementSibling)?.focus();
  }
});

form.addEventListener('submit', (e) => {
  e.preventDefault();
  submitForm();
});
form.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
    e.preventDefault();
    submitForm();
  }
});
form.elements.name.addEventListener('input', () => setError('name', false));
form.elements.email.addEventListener('input', () => setError('email', false));

// Escape or clicking outside the form: close, but ask first if something changed.
dialog.addEventListener('cancel', (e) => {
  e.preventDefault();
  closeForm();
});
dialog.addEventListener('mousedown', (e) => {
  if (e.target === dialog) closeForm();
});

for (const b of document.querySelectorAll('.theme button')) {
  b.addEventListener('click', async () => showTheme(await api.setTheme(b.dataset.theme)));
}

api.onMenu((cmd) => {
  if (cmd === 'check-updates') return checkForUpdates({ manual: true });
  if (dialog.open && cmd !== 'new') return;
  if (cmd === 'new' && !dialog.open) openForm();
  else if (cmd === 'find') $('search').focus();
  else if (cmd === 'export-xlsx') exportAs('xlsx');
  else if (cmd === 'export-csv') exportAs('csv');
});

// ---------- Start ----------

(async function start() {
  showTheme(await api.getTheme());
  try {
    const { contacts } = await api.load();
    state.contacts = contacts;
  } catch (err) {
    toast('Could not open your contacts file, so nothing will be saved. Your file was not changed.', { error: true, action: 'Show file', onAction: () => api.reveal() });
    console.error(cleanError(err));
  }
  render();
  setTimeout(() => checkForUpdates(), 3000);
})();
