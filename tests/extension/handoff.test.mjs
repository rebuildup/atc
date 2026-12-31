// Contract tests for the submit-handoff flow (#874): the service
// worker claims a trial once, gates on the signed-in account, injects
// the MAIN-world fill pinned to the sender document, and acks the
// outcome. Loads the real background.js into a vm with a chrome mock;
// the injected fill func runs against a fake DOM in a second vm
// context so the serialized function is exercised for real.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import vm from 'node:vm';
import { webcrypto } from 'node:crypto';

const SRC = readFileSync(
    path.resolve(
        path.dirname(fileURLToPath(import.meta.url)),
        '../../src/resources/background.js'
    ),
    'utf8'
);

const PORT = 41000;
const TOKEN = 'a'.repeat(48);
const TRIAL = 'b'.repeat(48);
const SOURCE = 'fn main() {\n    println!("hi");\n}\n';

async function sha256Hex(text) {
    const digest = await webcrypto.subtle.digest(
        'SHA-256',
        new TextEncoder().encode(text)
    );
    return Array.from(new Uint8Array(digest))
        .map((b) => b.toString(16).padStart(2, '0'))
        .join('');
}

const SOURCE_SHA = await sha256Hex(SOURCE);

const PAYLOAD = {
    contest: 'abc350',
    task: 'abc350_a',
    language_id: '6900',
    language_name: 'Rust (1.89.0)',
    source: SOURCE,
    expected_account: 'tourist',
    source_sha256: SOURCE_SHA,
};

const SUBMIT_SENDER = {
    tab: { id: 7 },
    frameId: 0,
    documentId: 'doc-submit',
    url: 'https://atcoder.jp/contests/abc350/submit',
};

// --- fake DOM ---------------------------------------------------------
// Just enough surface for atcSubmitHandoffFill: the func's selectors
// are routed by substring so the fake stays tiny.

function makeOption(value, text) {
    return { value, text };
}

// Tiny matcher for the source-control selector used by the fill. It
// deliberately distinguishes `textarea#sourceCode` from a bare
// `#sourceCode`: the real page has a non-textarea container with that
// id, and only the textarea-tagged alternatives may match it.
function sourceNodeMatches(node, sel) {
    const tag = String(node && node.tagName || '').toUpperCase();
    const isTextarea = tag === 'TEXTAREA';
    if (
        sel.includes("textarea[name='sourceCode']") &&
        isTextarea &&
        node.name === 'sourceCode'
    ) {
        return true;
    }
    if (sel.includes('textarea#sourceCode') && isTextarea && node.id === 'sourceCode') {
        return true;
    }
    if (
        sel.includes('textarea#plain-textarea') &&
        isTextarea &&
        node.id === 'plain-textarea'
    ) {
        return true;
    }
    // Legacy broad alternatives matched any tag; keep that behavior
    // only when the selector really has a bare id alternative.
    if (!sel.includes('textarea#sourceCode') && node.id === 'sourceCode') {
        return true;
    }
    if (!sel.includes('textarea#plain-textarea') && node.id === 'plain-textarea') {
        return true;
    }
    return false;
}

function makeElement(attrs = {}) {
    return {
        tagName: attrs.tagName || 'div',
        name: attrs.name,
        id: attrs.id,
        hidden: !!attrs.hidden,
        isConnected: attrs.isConnected !== false,
        style: attrs.style || {},
        value: attrs.value || '',
        options: attrs.options || [],
        listeners: [],
        onEvent: null,
        dispatchEvent(ev) {
            this.listeners.push(ev && ev.type ? ev.type : String(ev));
            if (typeof this.onEvent === 'function') this.onEvent(ev);
            return true;
        },
        closest() {
            return attrs.closest || null;
        },
        querySelector(sel) {
            if (typeof sel !== 'string') return null;
            if (sel.includes('select[')) return attrs.querySelect || null;
            if (sel.includes('input[')) return attrs.queryInput || null;
            return null;
        },
    };
}

// --- fake dialog DOM ---------------------------------------------------
// Just enough surface for the in-page keep/replace/cancel confirmation:
// createElement nodes with attributes, children, listeners, and a body
// that auto-answers the dialog so tests stay deterministic.

function makeDomNode(tag = 'div') {
    return {
        tagName: String(tag).toUpperCase(),
        children: [],
        parentNode: null,
        style: {},
        attributes: {},
        listeners: {},
        textContent: '',
        value: '',
        disabled: false,
        isConnected: true,
        setAttribute(key, value) {
            this.attributes[key] = String(value);
        },
        getAttribute(key) {
            return this.attributes[key];
        },
        appendChild(child) {
            child.parentNode = this;
            this.children.push(child);
            return child;
        },
        remove() {
            if (this.parentNode) {
                const siblings = this.parentNode.children;
                const at = siblings.indexOf(this);
                if (at >= 0) siblings.splice(at, 1);
            }
            this.isConnected = false;
        },
        addEventListener(type, fn) {
            (this.listeners[type] ||= []).push(fn);
        },
        removeEventListener(type, fn) {
            const fns = this.listeners[type];
            if (!fns) return;
            const at = fns.indexOf(fn);
            if (at >= 0) fns.splice(at, 1);
        },
        dispatchEvent(ev) {
            for (const fn of [...(this.listeners[ev && ev.type] || [])]) {
                fn(ev);
            }
            return true;
        },
        click() {
            this.dispatchEvent({ type: 'click', isTrusted: true });
        },
        focus() {},
    };
}

function* walkDom(node) {
    yield node;
    for (const child of node.children || []) {
        yield* walkDom(child);
    }
}

const CONFIRM_LABELS = {
    keep: '下書きを残す',
    replace: '保存済みソースで置き換える',
    cancel: 'キャンセル',
};

// Clicks the dialog button matching `choice` (a real trusted click),
// after an optional page mutation hook — used to simulate a draft
// edit landing while the confirmation is open.
function answerDialog(host, choice, before) {
    if (typeof before === 'function') before();
    const label = CONFIRM_LABELS[choice];
    for (const node of walkDom(host)) {
        if (node.tagName === 'BUTTON' && node.textContent === label) {
            node.click();
            return;
        }
    }
    throw new Error(`dialog button not found: ${choice}`);
}

function makeTextarea(value, id) {
    return makeElement({
        tagName: 'TEXTAREA',
        name: 'sourceCode',
        id,
        value,
    });
}

function makePage({
    task = 'abc350_a',
    taskMode = 'select', // 'select' | 'input' | 'none'
    languageId = '6900',
    languageName = 'Rust (1.89.0)',
    source = '',
    // Ace and the plain-textarea submit mirror may hold different
    // bytes on the real form; default both to `source`.
    aceSource,
    textareaSource,
    useAce = false,
    pathname = '/contests/abc350/submit',
    // How the in-page draft confirmation is answered: 'keep' (the
    // safe default), 'replace', 'cancel', or null to leave it open
    // until the confirmation timeout fires.
    confirmChoice = 'keep',
    // Optional page mutation run right before the dialog answer —
    // simulates a user edit landing while the prompt is open.
    beforeConfirm = null,
    // Extra source controls beyond the primary textarea — the guard
    // and restore logic must treat every writable field (#935 R1).
    extraTextareas = [],
    // Called once when the atc dialog node is appended — used to
    // inject page input while the confirmation is open (#935 R3).
    onDialog = null,
    // Called inside every crypto.subtle.digest with the hashed text —
    // used to land an edit during the final read-back hash (#935 R2).
    onDigest = null,
    // Source fields that live in a *different* form on the same page.
    // Document-wide selectors still match them, but they are not
    // submit targets and must never be written (#935 form ownership).
    foreignTextareas = [],
    // When false the Ace editor's container sits outside the submit
    // form — it must not be treated as a source control.
    aceInForm = true,
    // When false the primary source textarea is not inside the submit
    // form at all (it counts as a foreign field).
    formHasSource = true,
    // Non-textarea nodes that share the page's source-ish ids (the
    // real `#sourceCode` container div). They must never be treated
    // as writable source controls.
    sourceContainers = [],
    // Real AtCoder swaps the named language select when the task
    // changes. When true the fake page starts on task B with its own
    // language select and swaps to task A's select on change.
    taskLanguageSwap = false,
} = {}) {
    const taskSelect =
        taskMode === 'select'
            ? makeElement({
                  tagName: 'SELECT',
                  name: 'data.TaskScreenName',
                  id: 'select-task',
                  value: '',
                  options: [
                      makeOption('', 'Select task'),
                      makeOption('abc350_a', 'A - Task A'),
                      makeOption('abc350_b', 'B - Task B'),
                  ],
              })
            : null;
    const taskInput =
        taskMode === 'input'
            ? makeElement({
                  tagName: 'INPUT',
                  name: 'data.TaskScreenName',
                  id: 'select-task',
                  value: task,
              })
            : null;
    const makeLangSelect = (value) =>
        makeElement({
            tagName: 'SELECT',
            name: 'data.LanguageId',
            value,
            options: [
                makeOption('', 'Language'),
                makeOption(languageId, languageName),
                makeOption('7000', 'C++ (GCC 13.2.0)'),
            ],
        });
    // taskLanguageSwap models the real per-task language selects:
    // `langSelect` belongs to the initially selected task B, and
    // `altLangSelect` belongs to task A and becomes the named select
    // once the task control switches.
    const langSelect = makeLangSelect(taskLanguageSwap ? '7000' : '');
    const altLangSelect = taskLanguageSwap ? makeLangSelect('7000') : null;
    const form = makeElement({ tagName: 'FORM' });
    langSelect.closest = () => form;
    if (altLangSelect) altLangSelect.closest = () => form;
    if (taskLanguageSwap && taskSelect) {
        taskSelect.value = 'abc350_b';
        taskSelect.onEvent = (ev) => {
            if (ev && ev.type === 'change') {
                document._langSelects =
                    taskSelect.value === 'abc350_a'
                        ? [altLangSelect]
                        : [langSelect];
            }
        };
    }
    const textarea = makeElement({
        tagName: 'TEXTAREA',
        name: 'sourceCode',
        id: 'plain-textarea',
        value: textareaSource ?? source,
    });
    const textareas = [textarea, ...extraTextareas];
    const aceEditor = useAce
        ? {
              container: { marker: 'ace-container', style: {}, isConnected: true },
              _value: aceSource ?? source,
              getValue() {
                  return this._value;
              },
              setValue(v) {
                  this._value = v;
              },
          }
        : null;
    const aceRoot = useAce ? { parentElement: aceEditor.container } : null;
    // The submit form owns its source controls: only fields reachable
    // through form.querySelectorAll / form.contains are writable.
    const formSourceNodes = formHasSource
        ? [textarea, ...extraTextareas, ...sourceContainers]
        : [...extraTextareas, ...sourceContainers];
    form._textareas = formHasSource
        ? [textarea, ...extraTextareas]
        : [...extraTextareas];
    form._sourceNodes = formSourceNodes;
    form._aceRoot = aceRoot;
    form._aceContainer = aceEditor ? aceEditor.container : null;
    form._aceInForm = aceInForm;
    form.querySelectorAll = function (sel) {
        if (sel.includes('select[')) return taskSelect ? [taskSelect] : [];
        if (sel.includes('input[')) return taskInput ? [taskInput] : [];
        if (sel.includes('textarea') || sel.includes('#sourceCode') || sel.includes('#plain-textarea')) {
            return this._sourceNodes.filter((node) => sourceNodeMatches(node, sel));
        }
        if (sel.includes('.ace_editor')) {
            return this._aceRoot ? [this._aceRoot] : [];
        }
        return [];
    };
    form.querySelector = function (sel) {
        if (sel.includes('select[')) return taskSelect;
        if (sel.includes('input[')) return taskInput;
        if (sel.includes('.ace_editor')) return this._aceRoot;
        return null;
    };
    form.contains = function (node) {
        return this._aceInForm && node === this._aceContainer;
    };

    // The body auto-answers the atc confirmation dialog on the next
    // macrotask — the fill function is awaiting it, so the choice
    // lands deterministically while the prompt is open.
    const body = makeDomNode('body');
    const page = {
        document: null,
        window: null,
        taskSelect,
        taskInput,
        langSelect,
        altLangSelect,
        form,
        textarea,
        aceEditor,
    };
    body.appendChild = function (node) {
        node.parentNode = this;
        this.children.push(node);
        if (
            node.getAttribute &&
            node.getAttribute('role') === 'dialog'
        ) {
            if (confirmChoice) {
                setTimeout(
                    () => answerDialog(node, confirmChoice, beforeConfirm && (() => beforeConfirm(page))),
                    0
                );
            }
            if (onDialog) {
                setTimeout(() => onDialog(node), 0);
            }
        }
        return node;
    };
    const document = {
        _langSelects: [langSelect],
        // Document-wide queries still see foreign fields — the point
        // of the ownership fix is that the fill never uses them.
        _sourceNodes: formHasSource
            ? [...formSourceNodes, ...foreignTextareas]
            : [...extraTextareas, ...sourceContainers, ...foreignTextareas, textarea],
        _aceRoot: aceRoot,
        _aceContainer: aceEditor ? aceEditor.container : null,
        body,
        documentElement: body,
        _keyListeners: [],
        createElement: (tag) => makeDomNode(tag),
        addEventListener(type, fn) {
            this._keyListeners.push({ type, fn });
        },
        removeEventListener(type, fn) {
            this._keyListeners = this._keyListeners.filter(
                (l) => !(l.type === type && l.fn === fn)
            );
        },
        querySelectorAll(sel) {
            if (sel.includes('data.LanguageId')) return this._langSelects;
            if (sel.includes('textarea') || sel.includes('#sourceCode') || sel.includes('#plain-textarea')) {
                return this._sourceNodes.filter((node) => sourceNodeMatches(node, sel));
            }
            return [];
        },
        querySelector(sel) {
            if (sel.includes('.ace_editor')) return this._aceRoot;
            return null;
        },
        contains(node) {
            return node === this._aceContainer;
        },
    };
    const window = {
        location: { pathname },
        ace: useAce ? { editors: [aceEditor] } : undefined,
    };
    page.document = document;
    page.window = window;
    page.textareas = textareas;
    page.onDigest = onDigest;
    return page;
}

// Runs the serialized fill func in a fresh realm with the fake page.
async function runFillFunc(funcSource, payload, page) {
    // When the page registers a digest hook, route crypto.subtle
    // through it so a test can land an edit inside the hash await.
    const cryptoImpl = page.onDigest
        ? {
              subtle: {
                  digest: async (alg, data) => {
                      await page.onDigest(new TextDecoder().decode(data));
                      return webcrypto.subtle.digest(alg, data);
                  },
              },
          }
        : webcrypto;
    const context = vm.createContext({
        window: page.window,
        document: page.document,
        crypto: cryptoImpl,
        TextEncoder,
        TextDecoder,
        Event: class Event {
            constructor(type, init) {
                this.type = type;
                this.bubbles = init && init.bubbles;
            }
        },
        // The fill awaits macrotasks (change settle, read-back verify)
        // and may park on the in-page confirmation timeout.
        setTimeout,
        clearTimeout,
        console,
    });
    const factory = vm.runInContext(`(${funcSource})`, context);
    return factory(payload);
}

// --- service-worker harness -------------------------------------------

function makeHarness({
    claimStatus = 200,
    claimPayload = null,
    settings = null, // {status, url, html} or 'throw'
    page = null,
} = {}) {
    const calls = { fetch: [], executeScript: [], ack: [] };
    let listener = null;
    // In-flight mocked async hops. runHandoff is fire-and-forget, so
    // send() waits for this counter to reach zero instead of trusting
    // a fixed flush count.
    let pending = 0;
    const track = async (fn) => {
        pending += 1;
        try {
            return await fn();
        } finally {
            pending -= 1;
        }
    };

    const fetchImpl = (url, init) =>
        track(async () => {
        const u = String(url);
        calls.fetch.push({ url: u, init });
        if (u.endsWith('/submit/handoff/claim')) {
            if (claimStatus !== 200) {
                return { ok: false, status: claimStatus, json: async () => ({}) };
            }
            return {
                ok: true,
                status: 200,
                json: async () => claimPayload || PAYLOAD,
            };
        }
        if (u.endsWith('/submit/handoff/ack')) {
            calls.ack.push(JSON.parse(init.body));
            return { ok: true, status: 200, json: async () => ({ ok: true }) };
        }
        if (u === 'https://atcoder.jp/settings') {
            if (settings === 'throw') throw new Error('network down');
            const s = settings || {
                status: 200,
                url: 'https://atcoder.jp/settings',
                html: '<a href="/users/tourist">tourist</a>',
            };
            return {
                ok: s.status >= 200 && s.status < 300,
                status: s.status,
                url: s.url,
                text: async () => s.html || '',
            };
        }
        return { ok: false, status: 404 };
        });

    const sandbox = {
        console,
        fetch: fetchImpl,
        AbortSignal: { timeout: (ms) => ({ ms }) },
        URL,
        Promise,
        Set,
        Map,
        Number,
        String,
        Array,
        Object,
        JSON,
        RegExp,
        Date,
        setTimeout,
        clearTimeout,
        chrome: {
            cookies: {
                getAll: async () => [],
                get: async () => null,
                onChanged: { addListener() {} },
            },
            tabs: {
                onUpdated: { addListener() {} },
                onActivated: { addListener() {} },
                query: async () => [],
                get: async (id) => ({ id, url: '' }),
                create: async () => ({ id: 1 }),
                sendMessage: () => {},
            },
            action: {
                setBadgeText: async () => {},
                setBadgeBackgroundColor: async () => {},
            },
            storage: {
                session: {
                    get: async () => ({}),
                    set: async () => {},
                    remove: async () => {},
                },
                local: { get: async () => ({}), set: async () => {} },
                onChanged: { addListener() {} },
            },
            runtime: {
                onMessage: {
                    addListener(fn) {
                        listener = fn;
                    },
                },
                lastError: null,
                onStartup: { addListener() {} },
                onInstalled: { addListener() {} },
            },
            scripting: {
                executeScript: (opts) =>
                    track(async () => {
                    calls.executeScript.push(opts);
                    if (!opts.func || !page) return [{ result: null }];
                    const result = await runFillFunc(
                        opts.func.toString(),
                        opts.args[0],
                        page
                    );
                    return [{ result }];
                    }),
            },
            alarms: {
                create() {},
                onAlarm: { addListener() {} },
            },
        },
    };
    vm.createContext(sandbox);
    vm.runInContext(SRC, sandbox, { filename: 'background.js' });
    assert.ok(listener, 'background.js must register onMessage');

    async function send(message, sender) {
        await new Promise((resolve) => {
            listener(message, sender, resolve);
        });
        // runHandoff is fire-and-forget: wait until every mocked async
        // hop (claim/settings fetches, MAIN-world fill including its
        // threadpool SHA-256 read-back, ack fetch) has settled, then
        // confirm quiescence. Reaching the deadline is an explicit
        // failure, not a silent pass.
        const deadline = Date.now() + 5000;
        let quiet = 0;
        while (Date.now() < deadline) {
            for (let i = 0; i < 10; i++) {
                await new Promise((r) => setImmediate(r));
            }
            if (pending === 0) {
                quiet += 1;
                if (quiet >= 3) return;
            } else {
                quiet = 0;
            }
        }
        throw new Error(
            'handoff test timed out waiting for async work to settle'
        );
    }
    return { calls, send };
}

function pairingMessage(trial = TRIAL) {
    return {
        type: 'atc-handoff-pairing',
        port: PORT,
        token: TOKEN,
        expiresAt: Date.now() + 600000,
        trial,
    };
}

test('handoff fills the official form and acks filled', async () => {
    const page = makePage({ source: '' });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack.length, 1);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(h.calls.ack[0].source_sha256, SOURCE_SHA);
    assert.equal(h.calls.ack[0].trial, TRIAL);
    assert.equal(page.taskSelect.value, 'abc350_a');
    assert.equal(page.langSelect.value, '6900');
    assert.equal(page.textarea.value, SOURCE);
    // The submit control is never touched: no click, no submit.
    const inject = h.calls.executeScript[0];
    assert.equal(inject.world, 'MAIN');
    assert.deepEqual([...inject.target.documentIds], ['doc-submit']);
    assert.equal(inject.target.tabId, 7);
});

test('task change writes the language on the swapped select', async () => {
    // Real AtCoder keeps one language select per task and swaps the
    // named control on task change: the fill must re-resolve before
    // writing the language or it lands on the stale select (#935).
    const page = makePage({ source: '', taskLanguageSwap: true });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.taskSelect.value, 'abc350_a');
    assert.equal(page.altLangSelect.value, '6900');
    // The task-B select keeps its own value and is never the target.
    assert.equal(page.langSelect.value, '7000');
    assert.equal(page.textarea.value, SOURCE);
});

test('handoff fills through the Ace editor channel', async () => {
    const page = makePage({ source: '', useAce: true });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.aceEditor.getValue(), SOURCE);
    assert.equal(page.textarea.value, SOURCE);
});

const DRAFT = 'fn main() { /* user draft */ }';
const DRAFT_SHA = await sha256Hex(DRAFT);

test('a stable Ace draft with an empty submit mirror fills after replace', async () => {
    // Real AtCoder shape: Ace holds the draft while the hidden
    // plain-textarea mirror is still empty. The mirror must not make
    // the approved draft look changed during preparation.
    const page = makePage({
        source: '',
        aceSource: DRAFT,
        textareaSource: '',
        useAce: true,
        confirmChoice: 'replace',
    });
    page.textarea.style.display = 'none';
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(h.calls.ack[0].source_sha256, SOURCE_SHA);
    assert.equal(page.aceEditor.getValue(), SOURCE);
    assert.equal(page.textarea.value, SOURCE);
    assert.equal(page.taskSelect.value, 'abc350_a');
    assert.equal(page.langSelect.value, '6900');
});

test('the visible plain textarea is authoritative over a hidden Ace mirror', async () => {
    const page = makePage({
        source: '',
        aceSource: 'STALE HIDDEN ACE',
        textareaSource: DRAFT,
        useAce: true,
        confirmChoice: 'replace',
    });
    page.aceEditor.container.style.display = 'none';
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.aceEditor.getValue(), SOURCE);
    assert.equal(page.textarea.value, SOURCE);
});

test('ace editor resolves via container env without calling ace.edit', async () => {
    // AtCoder's ace build leaves `ace.editors` undefined and exposes
    // the live editor on the rendered container's `env`. `ace.edit()`
    // is a factory that re-renders the container — resolving through
    // it destroyed the user's editor on the real form (#935).
    const page = makePage({ source: '', useAce: true });
    let aceEditCalls = 0;
    page.window.ace = {
        edit() {
            aceEditCalls += 1;
            throw new Error('ace.edit must never be called');
        },
    };
    page.form._aceRoot.env = { editor: page.aceEditor };
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(aceEditCalls, 0);
    assert.equal(page.aceEditor.getValue(), SOURCE);
    assert.equal(page.textarea.value, SOURCE);
});

test('ace editor resolves via jQuery data when env is absent', async () => {
    const page = makePage({ source: '', useAce: true });
    page.window.ace = {
        edit() {
            throw new Error('ace.edit must never be called');
        },
    };
    const jq = () => ({
        data: (key) => (key === 'editor' ? page.aceEditor : undefined),
    });
    jq.fn = {};
    page.window.jQuery = jq;
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.aceEditor.getValue(), SOURCE);
    assert.equal(page.textarea.value, SOURCE);
});

test('a non-textarea #sourceCode container is never a source control', async () => {
    const container = makeElement({
        tagName: 'DIV',
        id: 'sourceCode',
        value: 'UNCHANGED CONTAINER',
    });
    const page = makePage({ source: '', sourceContainers: [container] });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.textarea.value, SOURCE);
    assert.equal(container.value, 'UNCHANGED CONTAINER');
});

test('different draft kept by the in-page confirmation changes nothing', async () => {
    const page = makePage({ source: DRAFT, confirmChoice: 'keep' });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_exists');
    assert.equal(h.calls.ack[0].draft_sha256, DRAFT_SHA);
    // Nothing on the form may change before the user chooses:
    // task, language, and source all stay exactly as found.
    assert.equal(page.textarea.value, DRAFT);
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
    assert.deepEqual(page.taskSelect.listeners, []);
    assert.deepEqual(page.langSelect.listeners, []);
});

test('in-page cancel aborts without touching the form', async () => {
    const page = makePage({ source: DRAFT, confirmChoice: 'cancel' });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'cancelled');
    assert.equal(page.textarea.value, DRAFT);
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('confirmation timeout keeps the draft', async () => {
    const page = makePage({ source: DRAFT, confirmChoice: null });
    const h = makeHarness({
        page,
        claimPayload: { ...PAYLOAD, confirm_timeout_ms: 1000 },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_exists');
    assert.equal(h.calls.ack[0].draft_sha256, DRAFT_SHA);
    assert.equal(page.textarea.value, DRAFT);
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('CRLF draft equal to LF payload fills without confirmation', async () => {
    const page = makePage({ source: SOURCE.replace(/\n/g, '\r\n') });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    // The normalized LF text is what lands in the form.
    assert.equal(page.textarea.value, SOURCE);
    assert.equal(page.taskSelect.value, 'abc350_a');
    assert.equal(page.langSelect.value, '6900');
});

test('same-source draft fills without confirmation', async () => {
    const page = makePage({ source: SOURCE });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.textarea.value, SOURCE);
});

test('in-page replace overwrites the draft; legacy approval fields are ignored', async () => {
    const page = makePage({ source: DRAFT, confirmChoice: 'replace' });
    const h = makeHarness({
        page,
        // Even if an older bridge still forwards approval fields they
        // cannot substitute for the in-page decision (#935 re-audit).
        claimPayload: {
            ...PAYLOAD,
            allow_replace: true,
            expected_draft_sha256: DRAFT_SHA,
        },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(h.calls.ack[0].source_sha256, SOURCE_SHA);
    assert.equal(page.textarea.value, SOURCE);
    assert.equal(page.taskSelect.value, 'abc350_a');
    assert.equal(page.langSelect.value, '6900');
});

test('legacy approval fields alone never overwrite the draft', async () => {
    const page = makePage({ source: DRAFT, confirmChoice: 'keep' });
    const h = makeHarness({
        page,
        claimPayload: {
            ...PAYLOAD,
            allow_replace: true,
            expected_draft_sha256: DRAFT_SHA,
        },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_exists');
    assert.equal(page.textarea.value, DRAFT);
});

test('draft drift during the in-page confirmation fails closed', async () => {
    const page = makePage({
        source: DRAFT,
        confirmChoice: 'replace',
        beforeConfirm: (p) => {
            p.textarea.value = 'fn main() { /* edited while deciding */ }';
        },
    });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_changed');
    assert.equal(page.textarea.value, 'fn main() { /* edited while deciding */ }');
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('a pre-write guard refusal never rewrites untouched source fields', async () => {
    // #935 re-audit R1: the user approves replacing the observed
    // drafts, then task preparation introduces a *new* third value.
    // The guard refuses before any source write; the old restore
    // rewrote every control holding the payload back to the draft —
    // destroying content this run never touched.
    const extraPayload = makeTextarea(SOURCE, 'extra-payload');
    const extraOther = makeTextarea('THIRD PARTY DRAFT', 'extra-other');
    const page = makePage({
        source: '',
        extraTextareas: [extraPayload, extraOther],
        confirmChoice: 'replace',
    });
    page.taskSelect.onEvent = (ev) => {
        if (ev && ev.type === 'change') {
            extraOther.value = 'NEW THIRD DURING PREP';
        }
    };
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_changed');
    // Every source field keeps its exact prior bytes: the primary and
    // the untouched approved field are not rewritten, and the page's
    // own new value is preserved rather than overwritten.
    assert.equal(page.textarea.value, '');
    assert.equal(extraPayload.value, SOURCE);
    assert.equal(extraOther.value, 'NEW THIRD DURING PREP');
    // Task/language writes from this run are restored.
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('an edit landing during the read-back hash fails closed', async () => {
    // #935 re-audit R2: the final crypto.subtle.digest await let a
    // user edit slip between verification and `filled`. The live
    // form is now re-resolved after the last async boundary.
    const page = makePage({
        source: '',
        onDigest: async (text) => {
            // Only the read-back hash of the just-written payload:
            // the early payload-integrity digest runs while the
            // textarea is still empty.
            if (text === SOURCE && page.textarea.value === SOURCE) {
                page.textarea.value = 'NEW EDIT DURING HASH';
            }
        },
    });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'error');
    // The user's later edit is preserved; task/language restored.
    assert.equal(page.textarea.value, 'NEW EDIT DURING HASH');
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('page-wide key input never approves the draft replacement', async () => {
    // #935 re-audit R3: a trusted 'r' keydown targeted at the source
    // editor must not substitute for pressing the dialog's replace
    // button. With the document-level key path removed, only the
    // timeout keeps the draft.
    const page = makePage({
        source: DRAFT,
        confirmChoice: null,
        onDialog: () => {
            for (const l of page.document._keyListeners) {
                if (l.type === 'keydown') {
                    l.fn({ key: 'r', isTrusted: true });
                }
            }
        },
    });
    const h = makeHarness({
        page,
        claimPayload: { ...PAYLOAD, confirm_timeout_ms: 1000 },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_exists');
    assert.equal(page.textarea.value, DRAFT);
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('a same-selector source field in another form is never written', async () => {
    // #935 form-ownership counterexample 1: the submit form holds an
    // empty source field while an unrelated form holds another empty
    // field matching the same selector. Only the in-form field is a
    // submit target.
    const foreign = makeTextarea('', 'foreign-source');
    const page = makePage({ source: '', foreignTextareas: [foreign] });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.textarea.value, SOURCE);
    assert.equal(foreign.value, '');
    assert.equal(page.taskSelect.value, 'abc350_a');
    assert.equal(page.langSelect.value, '6900');
});

test('no source control inside the submit form fails closed', async () => {
    // #935 form-ownership counterexample 2: the submit form has no
    // source field at all; only a foreign form's empty field matches
    // the document-wide selector. Nothing may be written anywhere.
    const foreign = makeTextarea('', 'foreign-source');
    const page = makePage({
        source: '',
        formHasSource: false,
        foreignTextareas: [foreign],
    });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.equal(foreign.value, '');
    assert.equal(page.textarea.value, '');
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('an Ace editor outside the submit form is not a source control', async () => {
    const foreign = makeTextarea('', 'foreign-source');
    const page = makePage({
        source: '',
        useAce: true,
        aceInForm: false,
        foreignTextareas: [foreign],
    });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    // The foreign Ace editor is untouched; the in-form textarea —
    // the actual submit mirror — receives the payload.
    assert.equal(page.aceEditor.getValue(), '');
    assert.equal(page.textarea.value, SOURCE);
    assert.equal(foreign.value, '');
});

test('a source edit during task/language preparation is never overwritten', async () => {
    const page = makePage({ source: '' });
    // The task change handler lands a user edit after the draft was
    // already read as empty — the pre-write guard must catch it.
    page.taskSelect.onEvent = (ev) => {
        if (ev && ev.type === 'change') {
            page.textarea.value = 'NEW UNSAVED EDIT';
        }
    };
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_changed');
    // The user's edit survives; the task/language writes are restored.
    assert.equal(page.textarea.value, 'NEW UNSAVED EDIT');
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('a later page-side task selection is never restored over', async () => {
    // #943 supervisor audit: restoreTaskLang must compare-and-
    // restore only the values this attempt wrote. A task selection
    // the page makes after our write is a third value — the failure
    // path's restore must leave it alone.
    const page = makePage({ source: '' });
    let thirdParty = false;
    page.taskSelect.onEvent = (ev) => {
        if (
            ev &&
            ev.type === 'change' &&
            !thirdParty &&
            page.taskSelect.value === 'abc350_a'
        ) {
            thirdParty = true;
            setTimeout(() => {
                page.taskSelect.value = 'abc350_b';
                page.taskSelect.dispatchEvent(
                    new Event('change', { bubbles: true })
                );
            }, 0);
        }
    };
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'error');
    // The page's own later selection survives; only the language
    // value this run wrote is reverted to the original.
    assert.equal(page.taskSelect.value, 'abc350_b');
    assert.equal(page.langSelect.value, '');
});

test('a language change that swaps the source control writes the live element', async () => {
    const page = makePage({ source: '' });
    const liveTextarea = page.document.createElement('textarea');
    liveTextarea.name = 'sourceCode';
    liveTextarea.id = 'live-source';
    // The official page replaces the textarea when the language
    // changes: the fill must re-resolve and write the *live* node,
    // never the stale reference captured before the change event.
    page.langSelect.onEvent = (ev) => {
        if (ev && ev.type === 'change') {
            page.document._sourceNodes = [liveTextarea];
            page.form._sourceNodes = [liveTextarea];
            page.form._textareas = [liveTextarea];
        }
    };
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(liveTextarea.value, SOURCE);
    assert.equal(page.textarea.value, '');
});

test('wrong signed-in account aborts before injection', async () => {
    const page = makePage({});
    const h = makeHarness({
        page,
        settings: {
            status: 200,
            url: 'https://atcoder.jp/settings',
            html: '<a href="/users/someone_else">someone_else</a>',
        },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.equal(h.calls.executeScript.length, 0);
});

test('anonymous session aborts as not signed in', async () => {
    const page = makePage({});
    const h = makeHarness({
        page,
        settings: {
            status: 200,
            url: 'https://atcoder.jp/login?continue=x',
            html: '',
        },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.match(h.calls.ack[0].detail, /not signed in/);
    assert.equal(h.calls.executeScript.length, 0);
});

test('handoff URL on a different page acks mismatch without injection', async () => {
    const page = makePage({});
    const h = makeHarness({ page });
    await h.send(pairingMessage(), {
        ...SUBMIT_SENDER,
        url: 'https://atcoder.jp/contests/abc351/submit',
    });
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.equal(h.calls.executeScript.length, 0);
});

test('sub-frame sender cannot drive a handoff', async () => {
    const page = makePage({});
    const h = makeHarness({ page });
    await h.send(pairingMessage(), { ...SUBMIT_SENDER, frameId: 1 });
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.equal(h.calls.executeScript.length, 0);
});

test('missing language option acks mismatch', async () => {
    const page = makePage({ languageId: '9999' });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.equal(page.textarea.value, '');
});

test('same language id with renamed display text acks mismatch', async () => {
    // The option keeps the bound id but its label no longer matches
    // the verified plan name exactly — a substring/superset label
    // must not pass (#955).
    const page = makePage({ languageName: 'Rust (1.89.0) (fork)' });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.equal(page.textarea.value, '');
});

test('disabled language option acks mismatch', async () => {
    const page = makePage({});
    page.langSelect.options[1].disabled = true;
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'mismatch');
    assert.equal(page.textarea.value, '');
});

test('fixed-task form verifies the bound task', async () => {
    const page = makePage({ taskMode: 'input', source: '' });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.textarea.value, SOURCE);
});

test('fixed-task form with wrong task acks mismatch', async () => {
    const page = makePage({ taskMode: 'input', task: 'abc350_b' });
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'mismatch');
});

test('duplicate pairing for one trial claims only once', async () => {
    const page = makePage({});
    const h = makeHarness({ page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    await h.send(pairingMessage(), SUBMIT_SENDER);
    const claims = h.calls.fetch.filter((f) =>
        String(f.url).endsWith('/submit/handoff/claim')
    );
    assert.equal(claims.length, 1);
    assert.equal(h.calls.ack.length, 1);
});

test('unknown or expired trial produces no ack', async () => {
    const page = makePage({});
    const h = makeHarness({ claimStatus: 404, page });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack.length, 0);
    assert.equal(h.calls.executeScript.length, 0);
});

test('malformed pairing never reaches the bridge', async () => {
    const page = makePage({});
    const h = makeHarness({ page });
    for (const bad of [
        { ...pairingMessage(), token: 'not-hex!' },
        { ...pairingMessage(), trial: '' },
        { ...pairingMessage(), expiresAt: Date.now() - 1000 },
        { ...pairingMessage(), port: 70000 },
    ]) {
        await h.send(bad, SUBMIT_SENDER);
    }
    assert.equal(h.calls.fetch.length, 0);
});
