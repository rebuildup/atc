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

function makeElement(attrs = {}) {
    return {
        value: attrs.value || '',
        options: attrs.options || [],
        listeners: [],
        dispatchEvent(ev) {
            this.listeners.push(ev && ev.type ? ev.type : String(ev));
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

function makePage({
    task = 'abc350_a',
    taskMode = 'select', // 'select' | 'input' | 'none'
    languageId = '6900',
    languageName = 'Rust (1.89.0)',
    source = '',
    useAce = false,
    pathname = '/contests/abc350/submit',
} = {}) {
    const taskSelect =
        taskMode === 'select'
            ? makeElement({
                  value: '',
                  options: [
                      makeOption('', 'Select task'),
                      makeOption('abc350_a', 'A - Task A'),
                      makeOption('abc350_b', 'B - Task B'),
                  ],
              })
            : null;
    const taskInput =
        taskMode === 'input' ? makeElement({ value: task }) : null;
    const langSelect = makeElement({
        value: '',
        options: [
            makeOption('', 'Language'),
            makeOption(languageId, languageName),
            makeOption('7000', 'C++ (GCC 13.2.0)'),
        ],
    });
    const form = makeElement({
        querySelect: taskSelect,
        queryInput: taskInput,
    });
    langSelect.closest = () => form;
    const textarea = makeElement({ value: source });
    const aceEditor = useAce
        ? {
              container: { marker: 'ace-container' },
              _value: source,
              getValue() {
                  return this._value;
              },
              setValue(v) {
                  this._value = v;
              },
          }
        : null;
    const aceRoot = useAce ? { parentElement: aceEditor.container } : null;

    const document = {
        _langSelects: [langSelect],
        _textareas: [textarea],
        _aceRoot: aceRoot,
        _aceContainer: aceEditor ? aceEditor.container : null,
        querySelectorAll(sel) {
            if (sel.includes('data.LanguageId')) return this._langSelects;
            if (sel.includes('textarea')) return this._textareas;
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
    return {
        document,
        window,
        taskSelect,
        taskInput,
        langSelect,
        textarea,
        aceEditor,
    };
}

// Runs the serialized fill func in a fresh realm with the fake page.
async function runFillFunc(funcSource, payload, page) {
    const context = vm.createContext({
        window: page.window,
        document: page.document,
        crypto: webcrypto,
        TextEncoder,
        Event: class Event {
            constructor(type, init) {
                this.type = type;
                this.bubbles = init && init.bubbles;
            }
        },
        // The fill awaits one macrotask before read-back verification.
        setTimeout,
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

test('existing different draft aborts with nothing changed', async () => {
    const page = makePage({ source: DRAFT });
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

test('approved replace overwrites the observed draft', async () => {
    const page = makePage({ source: DRAFT });
    const h = makeHarness({
        page,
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

test('replace approval bound to a stale draft fails closed', async () => {
    const page = makePage({ source: DRAFT });
    const h = makeHarness({
        page,
        claimPayload: {
            ...PAYLOAD,
            allow_replace: true,
            expected_draft_sha256: 'f'.repeat(64),
        },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'draft_changed');
    assert.equal(h.calls.ack[0].draft_sha256, DRAFT_SHA);
    assert.equal(page.textarea.value, DRAFT);
    assert.equal(page.taskSelect.value, '');
    assert.equal(page.langSelect.value, '');
});

test('replace approval with an emptied draft fills normally', async () => {
    const page = makePage({ source: '' });
    const h = makeHarness({
        page,
        claimPayload: {
            ...PAYLOAD,
            allow_replace: true,
            expected_draft_sha256: DRAFT_SHA,
        },
    });
    await h.send(pairingMessage(), SUBMIT_SENDER);
    assert.equal(h.calls.ack[0].result, 'filled');
    assert.equal(page.textarea.value, SOURCE);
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
