// atc bridge service worker.
//
// Owns everything that content scripts cannot do:
// - `chrome.cookies` read of `REVEL_SESSION` and POST /auth/import
//   (login pairing, one-time, kept in `chrome.storage.session`).
// - Badge status on atcoder.jp tabs + in-page status relay.

'use strict';

// Login pairings are keyed by `trial` (the per-attempt import
// capability): concurrent `atc login` runs each mint their own
// trial, and one attempt's delivery must never consume or clear a
// sibling attempt's pairing. Stored as an array under one key.
const LOGIN_PAIRINGS_KEY = 'atc.login.pairings';
const LEGACY_LOGIN_PAIRING_KEY = 'atc.login.pairing';
const STATE_PAIRINGS_KEY = 'atc.state.pairings';
const COOKIE_URL = 'https://atcoder.jp/';
const COOKIE_NAME = 'REVEL_SESSION';
const COOKIE_DOMAIN_SUFFIX = 'atcoder.jp';
const PAIRING_TTL_MS = 15 * 60 * 1000;
const KEEPALIVE_ALARM = 'atc-service-keepalive';

const BADGE = {
    synced: { text: 'AC', color: '#2da44e' },
    anonymous: { text: '--', color: '#6e7781' },
    unknown: { text: '?', color: '#bf8700' },
};

function sleep(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
}

// --- badge ------------------------------------------------------------

// Tabs currently showing an auth-operation badge override. The
// badge is a toolbar surface — it can never cover official UI —
// and each override carries a hard expiry so a dead service
// worker or lost terminal message cannot leave it stuck.
const AUTH_BADGE_MS = {
    connected: 8 * 1000,
};
const AUTH_BADGE_STYLE = {
    connected: { text: '✓', color: '#1a7f37' },
};
const authBadges = new Map(); // tabId -> {text, color, until}

async function badgeFor(tabId) {
    try {
        const op = authBadges.get(tabId);
        if (op && op.until > Date.now()) {
            await chrome.action.setBadgeText({ tabId, text: op.text });
            await chrome.action.setBadgeBackgroundColor({
                tabId,
                color: op.color,
            });
            return;
        }
        authBadges.delete(tabId);
        const cookies = await chrome.cookies.getAll({
            domain: COOKIE_DOMAIN_SUFFIX,
            name: COOKIE_NAME,
        });
        const state = cookies.length > 0 ? 'synced' : 'anonymous';
        await chrome.action.setBadgeText({ tabId, text: BADGE[state].text });
        await chrome.action.setBadgeBackgroundColor({
            tabId,
            color: BADGE[state].color,
        });
    } catch {
        await chrome.action.setBadgeText({ tabId, text: BADGE.unknown.text });
        await chrome.action.setBadgeBackgroundColor({
            tabId,
            color: BADGE.unknown.color,
        });
    }
}

// Scoped status signal: only the tab that is the counterpart of the
// auth operation sees the badge — never every AtCoder tab. Terminal
// states restore the cookie badge after a short delay; the expiry
// timestamp plus the restore alarm guarantee the override cannot
// outlive the operation even if this worker dies mid-flight.
function tabStatus(tabId, state) {
    const ms = AUTH_BADGE_MS[state];
    const style = AUTH_BADGE_STYLE[state];
    if (!Number.isInteger(tabId) || ms === undefined || !style) {
        return;
    }
    authBadges.set(tabId, { ...style, until: Date.now() + ms });
    badgeFor(tabId);
    const restore = () => badgeFor(tabId);
    setTimeout(restore, ms);
    // Alarm backup: survives a service-worker restart between the
    // override and its expiry.
    try {
        chrome.alarms.create(`atc-badge-${tabId}`, { when: Date.now() + ms });
    } catch {
        // Alarms unavailable (older runtime): the setTimeout above
        // and the next badgeFor trigger still bound the override.
    }
}

chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
    if (changeInfo.status !== 'complete') return;
    if (tab.url && tab.url.startsWith('https://atcoder.jp/')) {
        badgeFor(tabId);
    }
});

chrome.tabs.onActivated.addListener(({ tabId }) => {
    chrome.tabs.get(tabId, (tab) => {
        if (tab.url && tab.url.startsWith('https://atcoder.jp/')) {
            badgeFor(tabId);
        }
    });
});

// --- login pairing (per-trial, storage.session) -------------------------

function validLoginPairing(p) {
    return (
        p &&
        Number.isInteger(p.port) &&
        p.port >= 1 &&
        p.port <= 65535 &&
        typeof p.token === 'string' &&
        typeof p.trial === 'string' &&
        p.trial.length > 0 &&
        Number.isFinite(p.expiresAt) &&
        (p.expiresAt === 0 || p.expiresAt > Date.now())
    );
}

// Reads every live login pairing. Also folds in a pairing written
// by the pre-trial single-slot format so an in-flight login survives
// an extension reload mid-upgrade.
async function readLoginPairings() {
    try {
        const stored = await chrome.storage.session.get([
            LOGIN_PAIRINGS_KEY,
            LEGACY_LOGIN_PAIRING_KEY,
        ]);
        const list = Array.isArray(stored[LOGIN_PAIRINGS_KEY])
            ? [...stored[LOGIN_PAIRINGS_KEY]]
            : [];
        const legacy = stored[LEGACY_LOGIN_PAIRING_KEY];
        if (legacy && typeof legacy === 'object') {
            list.unshift(legacy);
        }
        return list.filter(validLoginPairing);
    } catch (error) {
        console.warn('[atc-login] cannot read pairing state', error);
        return [];
    }
}

async function storeLoginPairing(pairing) {
    await enqueuePairingWrite(async () => {
        const now = Date.now();
        const expiresAt = Number.isFinite(pairing.expiresAt)
            ? pairing.expiresAt === 0
                ? 0
                : Math.min(pairing.expiresAt, now + PAIRING_TTL_MS)
            : now + PAIRING_TTL_MS;
        const entry = {
            port: pairing.port,
            token: pairing.token,
            trial: pairing.trial,
            expiresAt,
            // The tab that drove this login attempt owns the
            // post-import badge — never "whichever tab messaged
            // last".
            tabId: Number.isInteger(pairing.tabId) ? pairing.tabId : null,
        };
        const stored = await chrome.storage.session.get([
            LOGIN_PAIRINGS_KEY,
            LEGACY_LOGIN_PAIRING_KEY,
        ]);
        const list = Array.isArray(stored[LOGIN_PAIRINGS_KEY])
            ? stored[LOGIN_PAIRINGS_KEY].filter(
                  (p) => !(p && p.trial === entry.trial)
              )
            : [];
        const legacy = stored[LEGACY_LOGIN_PAIRING_KEY];
        if (legacy && typeof legacy === 'object' && legacy.trial !== entry.trial) {
            list.unshift(legacy);
        }
        list.push(entry);
        try {
            await chrome.storage.session.set({
                [LOGIN_PAIRINGS_KEY]: list,
            });
            await chrome.storage.session.remove(LEGACY_LOGIN_PAIRING_KEY);
        } catch (error) {
            console.warn('[atc-login] cannot store pairing state', error);
        }
    });
}

// Removes exactly one trial's pairing — a completed or failed
// delivery must never clear a sibling login attempt.
async function removeLoginPairing(trial) {
    await enqueuePairingWrite(async () => {
        try {
            const stored = await chrome.storage.session.get(LOGIN_PAIRINGS_KEY);
            const list = Array.isArray(stored[LOGIN_PAIRINGS_KEY])
                ? stored[LOGIN_PAIRINGS_KEY]
                : [];
            const kept = list.filter((p) => !(p && p.trial === trial));
            if (kept.length === list.length) {
                return;
            }
            await chrome.storage.session.set({
                [LOGIN_PAIRINGS_KEY]: kept,
            });
        } catch (error) {
            console.warn('[atc-login] cannot clear pairing state', error);
        }
    });
}

// Trials with an import fetch in flight — prevents a second cookie
// event from double-delivering the same attempt within one worker
// lifetime.
const loginDeliveries = new Set();

async function deliver(cookie, pairing) {
    try {
        const response = await fetch(
            `http://127.0.0.1:${pairing.port}/auth/import`,
            {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Authorization: `Bearer ${pairing.token}`,
                },
                body: JSON.stringify({ session: cookie, trial: pairing.trial }),
            }
        );
        if (!response.ok) {
            console.warn(`[atc-login] bridge rejected request with HTTP ${response.status}`);
            return;
        }
        // The bridge accepted the session: this trial's pairing is
        // consumed and must not deliver again on later cookie
        // changes. Sibling trials keep their own pairings.
        await removeLoginPairing(pairing.trial);
        if (Number.isInteger(pairing.tabId)) {
            tabStatus(pairing.tabId, 'connected');
        }
        console.info('[atc-login] session accepted by atc');
    } catch (error) {
        // Bridge unreachable: this login attempt has ended, so its
        // pairing stops handling the cookie instead of lingering
        // until expiry.
        await removeLoginPairing(pairing.trial);
        console.warn('[atc-login] bridge unreachable; pairing cleared', error);
    }
}

// AtCoder issues `REVEL_SESSION` to anonymous visitors too, so a
// present cookie proves nothing: only a session that still
// authenticates against `/settings` may complete a login attempt.
// Delivering the anonymous value would consume the trial and make
// `atc login` fail its own credential verification.
async function sessionCookieAuthenticated() {
    try {
        const response = await fetch('https://atcoder.jp/settings', {
            credentials: 'include',
            redirect: 'follow',
        });
        if (!response.ok) {
            return false;
        }
        // Anonymous sessions are redirected to the login page.
        return new URL(response.url).pathname !== '/login';
    } catch {
        return false;
    }
}

async function attemptDelivery() {
    const pairings = await readLoginPairings();
    if (pairings.length === 0) {
        return;
    }
    let cookie = null;
    try {
        const found = await chrome.cookies.get({
            url: COOKIE_URL,
            name: COOKIE_NAME,
        });
        if (found && typeof found.value === 'string' && found.value.length > 0) {
            cookie = found.value;
        }
    } catch (error) {
        console.warn('[atc-login] cannot read cookies', error);
        return;
    }
    if (!cookie) {
        return;
    }
    if (!(await sessionCookieAuthenticated())) {
        console.info(
            '[atc-login] REVEL_SESSION present but not authenticated; waiting for sign-in'
        );
        return;
    }
    for (const pairing of pairings) {
        if (loginDeliveries.has(pairing.trial)) {
            continue;
        }
        loginDeliveries.add(pairing.trial);
        deliver(cookie, pairing).finally(() => {
            loginDeliveries.delete(pairing.trial);
        });
    }
}

// Fires when REVEL_SESSION appears or changes — this covers the case
// where the page was opened before the user finished logging in.
chrome.cookies.onChanged.addListener((changeInfo) => {
    const cookie = changeInfo && changeInfo.cookie;
    if (
        cookie &&
        cookie.name === COOKIE_NAME &&
        typeof cookie.domain === 'string' &&
        (cookie.domain === COOKIE_DOMAIN_SUFFIX ||
            cookie.domain.endsWith(`.${COOKIE_DOMAIN_SUFFIX}`))
    ) {
        attemptDelivery();
    }
});

// Pairing stores are read-modify-write arrays: concurrent stores for
// *different* ports would otherwise each read the pre-write array
// and the later write would silently drop the earlier port's
// pairing. Serialize every pairing mutation through this chain —
// same contract as stateCacheWriteQueue below.
let pairingWriteQueue = Promise.resolve();

function enqueuePairingWrite(work) {
    const run = pairingWriteQueue.then(work, work);
    pairingWriteQueue = run.catch(() => {});
    return run;
}

// --- state pairings (persistent, storage.local) -------------------------
//
// The read-only `atc-state=<port>.<token>` credential: accepted by
// `GET /state` only. Kept in a separate store from the
// login trial so the state-view permission can never reach `/auth/*`
// — the bridge enforces the same split server-side.

async function readStatePairings() {
    try {
        const stored = await chrome.storage.local.get(STATE_PAIRINGS_KEY);
        const pairings = stored[STATE_PAIRINGS_KEY];
        if (!Array.isArray(pairings)) {
            return [];
        }
        return pairings.filter(
            (p) =>
                p &&
                Number.isInteger(p.port) &&
                p.port >= 1 &&
                p.port <= 65535 &&
                typeof p.token === 'string' &&
                /^[0-9a-f]+$/i.test(p.token)
        );
    } catch (error) {
        console.warn('[atc-state] cannot read pairings', error);
        return [];
    }
}

async function storeStatePairing(port, token) {
    // One pairing per port. A new bridge can rotate the state token.
    await enqueuePairingWrite(async () => {
        const pairings = (await readStatePairings()).filter(
            (p) => p.port !== port
        );
        pairings.push({ port, token });
        try {
            await chrome.storage.local.set({ [STATE_PAIRINGS_KEY]: pairings });
        } catch (error) {
            console.warn('[atc-state] cannot store pairing', error);
        }
    });
}

async function removeStatePairing(port, token) {
    await enqueuePairingWrite(async () => {
        const pairings = await readStatePairings();
        const kept = pairings.filter(
            (p) => !(p.port === port && (token === undefined || p.token === token))
        );
        if (kept.length === pairings.length) {
            return;
        }
        try {
            await chrome.storage.local.set({ [STATE_PAIRINGS_KEY]: kept });
        } catch (error) {
            console.warn('[atc-state] cannot remove pairing', error);
        }
    });
}

function startStatePolling() {
    readStatePairings().then((pairings) => {
        for (const pairing of pairings) {
            stateLoop(pairing);
        }
    });
}

// --- run-state projection (#860) ----------------------------------------
//
// The SW is the ONLY fetcher of `GET /state`: one bounded poll per
// state pairing, results cached in `chrome.storage.local` so the
// last-known snapshot survives a service-worker restart. Content
// scripts and the popup pull snapshots through `atc-state-query`;
// state never triggers a broadcast to every tab, and a failed fetch
// keeps the previous snapshot marked unreachable — never live.

const STATE_POLL_MS = 3000;
const STATE_CACHE_KEY = 'atc.state.cache';
const STATE_ERROR_BACKOFF_MS = 5000;
// Bound on a single `/state` fetch — loopback should answer in ms,
// so a hung bridge thread must not stall the poll loop forever.
const STATE_FETCH_TIMEOUT_MS = 4000;
// Cached snapshots older than this are dropped at load: a bridge
// that has been gone for days must not resurrect as "last known".
const STATE_CACHE_MAX_AGE_MS = 7 * 24 * 60 * 60 * 1000;
// port -> pairing token of the running state loop.
const activeStatePolls = new Map();
// port -> { projectId, fetchedAt, dataAt, reachable, state }
//   fetchedAt: last poll *attempt* (success or failure)
//   dataAt:    last successful projection — the only timestamp
//              consumers may treat as "state as of"
const stateCache = new Map();

async function readStateCache() {
    try {
        const stored = await chrome.storage.local.get(STATE_CACHE_KEY);
        const entries = stored[STATE_CACHE_KEY];
        if (!entries || typeof entries !== 'object') {
            return {};
        }
        const out = {};
        const now = Date.now();
        for (const [port, entry] of Object.entries(entries)) {
            if (
                !entry ||
                typeof entry.projectId !== 'string' ||
                !Number.isFinite(entry.fetchedAt) ||
                now - entry.fetchedAt > STATE_CACHE_MAX_AGE_MS ||
                typeof entry.reachable !== 'boolean'
            ) {
                continue;
            }
            // A cached projection must belong to the project it is
            // filed under — a port recycled by a different workspace
            // must not inherit the old project's snapshot.
            const stateProject =
                entry.state && entry.state.project
                    ? entry.state.project.id
                    : null;
            if (stateProject !== null && stateProject !== entry.projectId) {
                continue;
            }
            // Legacy entries predate `dataAt`: reachable snapshots
            // were fetched at fetchedAt; unreachable ones have no
            // trustworthy data time.
            const dataAt = Number.isFinite(entry.dataAt)
                ? entry.dataAt
                : entry.reachable
                  ? entry.fetchedAt
                  : null;
            out[port] = { ...entry, dataAt };
        }
        return out;
    } catch (error) {
        console.warn('[atc-state] cannot read cache', error);
        return {};
    }
}

// Cache writes are serialized through this chain: every stateLoop
// reads-modifies-writes the same STATE_CACHE_KEY, and concurrent
// read→write pairs would otherwise let the later write resurrect a
// stale snapshot and drop a sibling port's entry.
let stateCacheWriteQueue = Promise.resolve();

function enqueueStateCacheWrite(work) {
    const run = stateCacheWriteQueue.then(work, work);
    stateCacheWriteQueue = run.catch(() => {});
    return run;
}

async function writeStateCache(port, entry, stillCurrent) {
    try {
        await enqueueStateCacheWrite(async () => {
            // Generation check *inside* the serialized section: a
            // rotated-out loop's queued write must not land after
            // the newer generation's snapshot — the pre-enqueue
            // check alone leaves a window across the queue wait.
            if (stillCurrent && !(await stillCurrent())) {
                return;
            }
            const all = await readStateCache();
            if (entry) {
                all[port] = entry;
            } else {
                delete all[port];
            }
            await chrome.storage.local.set({ [STATE_CACHE_KEY]: all });
        });
    } catch (error) {
        console.warn('[atc-state] cannot write cache', error);
    }
}

// Evicts a port's snapshot everywhere — called when its pairing is
// gone so `atc-state-query` never serves a project nothing can
// reach anymore.
async function dropStateCache(port) {
    stateCache.delete(port);
    await writeStateCache(port, null);
}

async function loadStateCache() {
    const entries = await readStateCache();
    for (const [port, entry] of Object.entries(entries)) {
        // A persisted `reachable: true` describes the moment it was
        // written, not now — the bridge may have exited while the
        // service worker was dead. Restore last-known *data* but
        // mark it unreachable until the next successful /state.
        stateCache.set(Number(port), { ...entry, reachable: false });
    }
    // Snapshots whose state pairing no longer exists are unreachable
    // forever — prune them instead of serving ghosts after a
    // service-worker restart.
    const pairings = await readStatePairings();
    const paired = new Set(pairings.map((p) => p.port));
    for (const port of [...stateCache.keys()]) {
        if (!paired.has(port)) {
            await dropStateCache(port);
        }
    }
}

function snapshotFor(reachable, state, projectId, dataAt) {
    return {
        projectId,
        fetchedAt: Date.now(),
        dataAt: dataAt ?? null,
        reachable,
        state: state || null,
    };
}

// Persist at most every STATE_PERSIST_MS, or immediately when
// reachability flips — storage.local must survive SW restarts but
// does not need a write per poll.
const STATE_PERSIST_MS = 30 * 1000;

async function persistState(port, entry, force, lastPersistAt, stillCurrent) {
    if (!force && Date.now() - lastPersistAt < STATE_PERSIST_MS) {
        return lastPersistAt;
    }
    await writeStateCache(port, entry, stillCurrent);
    return Date.now();
}

// `true` while `pairing` is still the stored generation for its
// port. Checked at the top of every poll *and* again after each
// awaited fetch: a response that lands after the pairing rotated
// belongs to a dead credential and must never overwrite the newer
// generation's snapshot.
async function statePairingCurrent(pairing) {
    const current = await readStatePairings();
    return current.some(
        (p) => p.port === pairing.port && p.token === pairing.token
    );
}

// Schema/protocol/freshness gate for a `/state` body: only a
// version-1 projection whose project id and generation timestamp
// are sane may become the cached snapshot. `generated_at_ms` far in
// the future means a bogus or misbound responder — reject it like a
// malformed body rather than stamping it "reachable".
const STATE_CLOCK_SKEW_MS = 60 * 1000;
// Lower bound for `generated_at_ms`: the bridge computes the
// projection per request, so a legit timestamp is ~now. A responder
// replaying an old snapshot must not be stamped reachable — the
// upper-bound skew check alone let arbitrarily stale projections in.
const STATE_PROJECTION_MAX_AGE_MS = 5 * 60 * 1000;

function stateProjectionUsable(state) {
    if (!state || typeof state !== 'object') return false;
    if (state.version !== 1) return false;
    const project = state.project;
    if (!project || typeof project.id !== 'string' || project.id.length === 0) {
        return false;
    }
    const generated = state.generated_at_ms;
    const now = Date.now();
    if (
        !Number.isFinite(generated) ||
        generated > now + STATE_CLOCK_SKEW_MS ||
        generated < now - STATE_PROJECTION_MAX_AGE_MS
    ) {
        return false;
    }
    return true;
}

async function stateLoop(pairing) {
    if (activeStatePolls.get(pairing.port) === pairing.token) {
        return;
    }
    activeStatePolls.set(pairing.port, pairing.token);
    let lastPersistAt = 0;
    try {
        for (;;) {
            if (!(await statePairingCurrent(pairing))) {
                // Pairing rotated or was removed. If a *newer*
                // generation for this port exists, its own loop owns
                // the snapshot now — leave it alone; only evict when
                // nothing can reach the bridge anymore.
                const current = await readStatePairings();
                if (!current.some((p) => p.port === pairing.port)) {
                    await dropStateCache(pairing.port);
                }
                return;
            }
            const previous = stateCache.get(pairing.port);
            let wait = STATE_POLL_MS;
            try {
                const response = await fetch(
                    `http://127.0.0.1:${pairing.port}/state`,
                    {
                        headers: {
                            Authorization: `Bearer ${pairing.token}`,
                        },
                        signal: AbortSignal.timeout(STATE_FETCH_TIMEOUT_MS),
                    }
                );
                // Generation re-check after the awaited fetch:
                // a slow response from a rotated-out credential
                // must not overwrite the current snapshot — on
                // success *or* failure paths alike.
                if (!(await statePairingCurrent(pairing))) {
                    return;
                }
                if (response.status === 200) {
                    const state = await response.json().catch(() => null);
                    // Second generation check after the body parse:
                    // `response.json()` is another await during which
                    // the pairing can rotate.
                    if (!(await statePairingCurrent(pairing))) {
                        return;
                    }
                    const projectId =
                        state && state.project ? state.project.id : null;
                    if (stateProjectionUsable(state)) {
                        const entry = snapshotFor(
                            true,
                            state,
                            projectId,
                            Date.now()
                        );
                        stateCache.set(pairing.port, entry);
                        lastPersistAt = await persistState(
                            pairing.port,
                            entry,
                            !previous || !previous.reachable,
                            lastPersistAt,
                            () => statePairingCurrent(pairing)
                        );
                    } else if (previous) {
                        // Malformed projection: keep last-known data
                        // and its dataAt, mark unreachable.
                        const entry = {
                            ...previous,
                            reachable: false,
                            fetchedAt: Date.now(),
                        };
                        stateCache.set(pairing.port, entry);
                        lastPersistAt = await persistState(
                            pairing.port,
                            entry,
                            previous.reachable,
                            lastPersistAt,
                            () => statePairingCurrent(pairing)
                        );
                    }
                } else if (response.status === 401) {
                    // Drop only this expired generation and its snapshot.
                    await removeStatePairing(pairing.port, pairing.token);
                    const stillPaired = (await readStatePairings()).some(
                        (p) => p.port === pairing.port
                    );
                    if (!stillPaired) {
                        await dropStateCache(pairing.port);
                    }
                    return;
                } else {
                    wait = STATE_ERROR_BACKOFF_MS;
                    if (previous && previous.reachable) {
                        const entry = {
                            ...previous,
                            reachable: false,
                            fetchedAt: Date.now(),
                        };
                        stateCache.set(pairing.port, entry);
                        lastPersistAt = await persistState(
                            pairing.port,
                            entry,
                            true,
                            lastPersistAt,
                            () => statePairingCurrent(pairing)
                        );
                    }
                }
            } catch {
                // Bridge down between commands or fetch timed out:
                // keep last-known data (and its dataAt) marked
                // unreachable, and retry — unless this generation
                // was rotated out while the fetch was in flight.
                if (!(await statePairingCurrent(pairing))) {
                    return;
                }
                wait = STATE_ERROR_BACKOFF_MS;
                if (previous && previous.reachable) {
                    const entry = {
                        ...previous,
                        reachable: false,
                        fetchedAt: Date.now(),
                    };
                    stateCache.set(pairing.port, entry);
                    lastPersistAt = await persistState(
                        pairing.port,
                        entry,
                        true,
                        lastPersistAt,
                        () => statePairingCurrent(pairing)
                    );
                }
            }
            await sleep(wait);
        }
    } finally {
        if (activeStatePolls.get(pairing.port) === pairing.token) {
            activeStatePolls.delete(pairing.port);
        }
    }
}

// Dedupes cached snapshots by projectId (several pairings can front
// the same project; freshest dataAt wins).
function dedupeStateProjects(projectId) {
    const byProject = new Map();
    for (const entry of stateCache.values()) {
        if (!entry.projectId) continue;
        if (projectId && entry.projectId !== projectId) continue;
        const prev = byProject.get(entry.projectId);
        // Dedupe by dataAt — the last *successful* projection time —
        // not fetchedAt (last attempt): an unreachable entry that
        // polled recently must not mask a slightly older but still
        // authoritative snapshot from another pairing.
        const stamp = entry.dataAt ?? entry.fetchedAt;
        const prevStamp = prev ? (prev.dataAt ?? prev.fetchedAt) : -1;
        if (!prev || stamp > prevStamp) {
            byProject.set(entry.projectId, {
                projectId: entry.projectId,
                fetchedAt: entry.fetchedAt,
                dataAt: entry.dataAt ?? null,
                reachable: entry.reachable,
                state: entry.state,
            });
        }
    }
    return byProject;
}

// `atc-state-query` from an extension page (popup/options) → latest
// snapshots, deduplicated by projectId. This is the ONLY caller that
// sees every paired project — it is the explicit project-selection
// surface. Never includes tokens, ports, or paths.
function stateQuery(sendResponse, projectId) {
    sendResponse({
        ok: true,
        projects: [...dedupeStateProjects(projectId).values()],
    });
}

// `atc-state-query` from a content script → scoped projection only.
// The scope is derived from the SENDER's tab URL (never from the
// message body, which a compromised content context could lie
// about): only problems inside the sender's own contest — and, on a
// task page, only that task — are returned, as per-problem entries
// carrying account/reachability/dataAt plus live activities. Other
// projects' unrelated work never leaves the service worker.
function scopedStateQuery(sendResponse, scope) {
    const entries = [];
    for (const p of dedupeStateProjects(null).values()) {
        const state = p.state;
        if (!state || typeof state !== 'object') continue;
        const account =
            state.project && typeof state.project.account === 'string'
                ? state.project.account
                : null;
        const problems = [];
        const results = Array.isArray(state.results) ? state.results : [];
        for (const r of results) {
            if (!r || r.contest !== scope.contest) continue;
            if (scope.task && r.task !== scope.task) continue;
            problems.push(r);
        }
        const taskKey = scope.task ? `${scope.contest}/${scope.task}` : null;
        const activities = (Array.isArray(state.activities) ? state.activities : [])
            .filter(
                (a) =>
                    a &&
                    typeof a.problem === 'string' &&
                    a.problem.startsWith(`${scope.contest}/`) &&
                    (!taskKey || a.problem === taskKey)
            );
        if (problems.length === 0 && activities.length === 0) continue;
        entries.push({
            projectId: p.projectId,
            account,
            reachable: p.reachable,
            dataAt: p.dataAt ?? null,
            problems,
            activities,
        });
    }
    sendResponse({ ok: true, scope, entries });
}

// Extracts the contest/task scope a sender is allowed to see, from
// its own URL. Returns null for non-AtCoder or non-contest pages.
function senderScope(senderUrl) {
    let u;
    try {
        u = new URL(senderUrl);
    } catch {
        return null;
    }
    if (u.origin !== 'https://atcoder.jp') {
        return null;
    }
    const cm = /^\/contests\/([^/]+)/.exec(u.pathname);
    if (!cm) {
        return null;
    }
    const tm = /^\/contests\/[^/]+\/tasks\/([^/?#]+)/.exec(u.pathname);
    return { contest: cm[1], task: tm ? tm[1] : null };
}

// --- restricted read-only fetch proxy -----------------------------------
//
// Page-assist modules may need public data that the page's CSP
// connect-src would block (e.g. kenkoooo.com). This handler is not a
// generic proxy: it accepts GET requests to an explicit route table
// only, never forwards cookies or credentials, refuses redirects,
// bounds the response size, and only answers senders that are our
// content script running in the top frame of an atcoder.jp page.

const FETCH_PROXY_TIMEOUT_MS = 15000;
const FETCH_PROXY_MAX_BYTES = 32 * 1024 * 1024;

// Each route pins host + exact path shape + the only query keys the
// modules legitimately send. Anything else is rejected before fetch.
const FETCH_PROXY_ROUTES = [
    {
        host: 'kenkoooo.com',
        routes: [
            {
                path: /^\/atcoder\/resources\/(?:contests|problems|problem-models)\.json$/,
                params: [],
            },
            {
                path: /^\/atcoder\/atcoder-api\/v3\/user\/submission_count$/,
                params: ['user', 'from_second', 'to_second'],
            },
            {
                path: /^\/atcoder\/atcoder-api\/v3\/user\/submissions$/,
                params: ['user', 'from_second'],
            },
        ],
    },
    {
        host: 'data.ac-predictor.com',
        routes: [
            { path: /^\/contest-details\.json$/, params: [] },
            { path: /^\/aperfs\/[A-Za-z0-9_-]+\.json$/, params: [] },
        ],
    },
];

function atcoderTopFrameSender(sender) {
    return (
        sender &&
        sender.tab &&
        typeof sender.tab.id === 'number' &&
        sender.frameId === 0 &&
        typeof sender.url === 'string' &&
        sender.url.startsWith('https://atcoder.jp/')
    );
}

async function readBodyCapped(response) {
    if (!response.body) {
        const text = await response.text();
        if (text.length > FETCH_PROXY_MAX_BYTES) {
            throw new Error('response too large');
        }
        return text;
    }
    const reader = response.body.getReader();
    const chunks = [];
    let total = 0;
    for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        total += value.byteLength;
        if (total > FETCH_PROXY_MAX_BYTES) {
            await reader.cancel();
            throw new Error('response too large');
        }
        chunks.push(value);
    }
    const merged = new Uint8Array(total);
    let offset = 0;
    for (const chunk of chunks) {
        merged.set(chunk, offset);
        offset += chunk.byteLength;
    }
    return new TextDecoder().decode(merged);
}

function fetchProxy(message, sender, sendResponse) {
    if (!atcoderTopFrameSender(sender)) {
        sendResponse({ ok: false, error: 'sender not allowed' });
        return false;
    }
    let url;
    try {
        url = new URL(typeof message.url === 'string' ? message.url : '');
    } catch {
        sendResponse({ ok: false, error: 'invalid url' });
        return false;
    }
    if (url.protocol !== 'https:' || url.username || url.password) {
        sendResponse({ ok: false, error: 'url not allowed' });
        return false;
    }
    const host = FETCH_PROXY_ROUTES.find((r) => r.host === url.hostname);
    const route =
        host &&
        host.routes.find(
            (r) =>
                r.path.test(url.pathname) &&
                [...url.searchParams.keys()].every((k) => r.params.includes(k))
        );
    if (!route) {
        sendResponse({ ok: false, error: 'url not allowed' });
        return false;
    }
    const headers = {};
    if (message.headers && typeof message.headers === 'object') {
        for (const key of ['if-none-match', 'accept']) {
            const value = message.headers[key];
            if (typeof value === 'string') headers[key] = value;
        }
    }
    fetch(url.href, {
        method: 'GET',
        headers,
        credentials: 'omit',
        redirect: 'error',
        signal: AbortSignal.timeout(FETCH_PROXY_TIMEOUT_MS),
    })
        .then(async (res) => {
            const isRevalidate = res.status === 304;
            sendResponse({
                // ok = transport succeeded; callers interpret status
                // (304 revalidation is a success, not an HTTP error).
                ok: true,
                status: res.status,
                etag: res.headers.get('etag') || '',
                body:
                    res.ok || isRevalidate
                        ? await readBodyCapped(res)
                        : '',
            });
        })
        .catch((error) => sendResponse({ ok: false, error: String(error) }));
    return true;
}

// --- MAIN-world page modules ---------------------------------------------
//
// Catalog entries with `world: 'main'` need page globals (Vue
// instances, CreateJS, page jQuery) that isolated content scripts
// cannot see. modules.js reports the desired state; this worker
// injects main/<id>.js into the MAIN world and pushes config through
// atcMainConfigure. Module files are idempotent: they register
// window.__atcMainModules[id] once per document and react to
// onConfig({enabled, mode}) for later changes.

// Serialized into the page by chrome.scripting.executeScript — must
// stay self-contained (no closure references). Returns false when the
// live document URL falls outside the module's urlPrefixes so the
// caller can skip the module-file injection.
function atcMainConfigure(id, config, urlPrefixes) {
    const path = window.location ? window.location.pathname || '' : '';
    const allowed =
        !Array.isArray(urlPrefixes) ||
        urlPrefixes.length === 0 ||
        urlPrefixes.some(
            (prefix) => typeof prefix === 'string' && path.startsWith(prefix)
        );
    if (!allowed) {
        return false;
    }
    window.__atcMainConfig = window.__atcMainConfig || {};
    window.__atcMainConfig[id] = config;
    const modules = window.__atcMainModules || {};
    const mod = modules[id];
    if (mod && typeof mod.onConfig === 'function') {
        try {
            mod.onConfig(config);
        } catch (error) {
            console.warn('[atc-main:' + id + '] onConfig failed', error);
        }
    }
    return true;
}

// The only catalog entries allowed to run in the MAIN world, mapped
// to the exact file injected for each, plus the pathname prefixes
// each may run under. Kept in sync with catalog.js `world: 'main'`
// entries by contract test; never derive the file path or scope
// from the message id.
const MAIN_MODULE_FILES = {
    'perf-graph': 'main/perf-graph.js',
    'standings-analysis': 'main/standings-analysis.js',
};
const MAIN_MODULE_SCOPES = {
    'perf-graph': ['/users/'],
    'standings-analysis': ['/contests/'],
};
const MAIN_MODULE_IDS = new Set(Object.keys(MAIN_MODULE_FILES));

async function syncMainModule(sender, message) {
    const id = typeof message.id === 'string' ? message.id : '';
    const documentId =
        typeof sender.documentId === 'string' ? sender.documentId : '';
    if (
        !atcoderTopFrameSender(sender) ||
        !MAIN_MODULE_IDS.has(id) ||
        !documentId
    ) {
        return;
    }
    // The module's catalog urlPrefixes must cover the sender document;
    // the same check runs again inside the target document below.
    const prefixes = MAIN_MODULE_SCOPES[id] || [];
    let senderPath = '';
    try {
        senderPath = new URL(sender.url).pathname;
    } catch {
        return;
    }
    if (
        prefixes.length > 0 &&
        !prefixes.some((prefix) => senderPath.startsWith(prefix))
    ) {
        return;
    }
    const config = {
        enabled: message.enabled === true,
        mode: typeof message.mode === 'string' ? message.mode : undefined,
    };
    // Pin the target to the exact document that sent the message: a
    // same-tab or same-origin navigation invalidates the documentId
    // and the injection fails instead of landing in the new document.
    // InjectionTarget requires tabId; documentIds is an additional
    // constraint, not a substitute.
    const target = {
        tabId: sender.tab.id,
        documentIds: [documentId],
    };
    let scopeOk = false;
    try {
        const results = await chrome.scripting.executeScript({
            target,
            world: 'MAIN',
            func: atcMainConfigure,
            args: [id, config, prefixes],
        });
        scopeOk = !!(results && results[0] && results[0].result === true);
    } catch {
        // Document navigated away or cannot be scripted; the next
        // reconcile on the new document retries.
        return;
    }
    if (!config.enabled || !scopeOk) {
        return;
    }
    try {
        await chrome.scripting.executeScript({
            target,
            world: 'MAIN',
            files: [MAIN_MODULE_FILES[id]],
        });
    } catch (error) {
        console.warn(`[atc] main module inject failed: ${id}`, error);
    }
}

// --- atc-open-tabs -------------------------------------------------------
// The problem-nav module asks the worker to open the official task list.
// window.open() bursts are popup-blocked once the user gesture is
// spent on a fetch, so tabs are created here instead. Every URL must
// match the strict task-page shape for the sender's own contest;
// anything else is dropped.

const OPEN_TABS_MAX = 20;
const TASK_URL_RE =
    /^https:\/\/atcoder\.jp\/contests\/([A-Za-z0-9_-]+)\/tasks\/[A-Za-z0-9_-]+\/?$/;

// Tabs may only be opened for the contest the sender is actually on:
// derive the contest id from the sender document's own URL and drop
// every candidate that names a different contest.
function senderContestId(sender) {
    try {
        const m = /^\/contests\/([^/]+)/.exec(new URL(sender.url).pathname);
        return m ? m[1] : null;
    } catch {
        return null;
    }
}

async function openTaskTabs(message, sender, sendResponse) {
    if (!atcoderTopFrameSender(sender)) {
        sendResponse({ ok: false, error: 'sender not allowed', opened: 0 });
        return;
    }
    const contestId = senderContestId(sender);
    if (!contestId) {
        sendResponse({ ok: false, error: 'no contest context', opened: 0 });
        return;
    }
    const urls = Array.isArray(message.urls) ? message.urls : [];
    const valid = [];
    const seen = new Set();
    for (const url of urls) {
        if (typeof url !== 'string') continue;
        const m = TASK_URL_RE.exec(url);
        if (!m || m[1] !== contestId) continue;
        if (seen.has(url)) continue;
        seen.add(url);
        valid.push(url);
        if (valid.length >= OPEN_TABS_MAX) break;
    }
    let opened = 0;
    for (const url of valid) {
        try {
            await chrome.tabs.create({ url, active: false });
            opened += 1;
        } catch (error) {
            console.warn('[atc] open-task tab failed', url, error);
        }
    }
    sendResponse({ ok: true, opened, requested: valid.length });
}

// --- action popup state -------------------------------------------------
// The popup asks for a read-only snapshot: whether an AtCoder session
// cookie is visible to the browser (same check the badge uses) and
// whether any state pairing is stored. No tokens or ports leave the
// worker — only booleans.

async function popupState() {
    let cookieState = 'unknown';
    try {
        const cookies = await chrome.cookies.getAll({
            domain: COOKIE_DOMAIN_SUFFIX,
            name: COOKIE_NAME,
        });
        cookieState = cookies.length > 0 ? 'synced' : 'anonymous';
    } catch {
        cookieState = 'unknown';
    }
    const pairings = await readStatePairings();
    return { cookieState, statePaired: pairings.length > 0 };
}

// --- submit handoff (#874) -------------------------------------------------
//
// `atc submit` on a Turnstile-protected form registers a trial on the
// loopback bridge and opens the official submit page with an
// `atc-handoff` fragment. This worker claims the trial exactly once —
// the handoff token is a browser-held, TTL-bound capability the
// bridge accepts only on `/submit/handoff/claim|ack` — verifies the
// signed-in account against `/settings`, injects the form fill into
// the MAIN world pinned to the sender document, and acks the outcome.
// The user completes authentication and clicks Submit themselves:
// this flow never submits, never retries, and never overwrites an
// existing draft.

const HANDOFF_FETCH_TIMEOUT_MS = 15000;
const HANDOFF_MAX_SOURCE = 512 * 1024;
const HANDOFF_RESULTS = new Set([
    'filled',
    'cancelled',
    'mismatch',
    'draft_exists',
    'draft_changed',
    'error',
]);
// trial -> 'running' | 'done': in-memory dedupe so a re-sent pairing
// (hashchange, reload, second tab) cannot double-drive one attempt.
// The bridge enforces claim-once regardless; this map only saves a
// round-trip and keeps ack ordering deterministic.
const handoffRuns = new Map();

function validHandoffPairing(p) {
    return (
        p &&
        Number.isInteger(p.port) &&
        p.port >= 1 &&
        p.port <= 65535 &&
        typeof p.token === 'string' &&
        /^[0-9a-f]+$/i.test(p.token) &&
        typeof p.trial === 'string' &&
        /^[0-9a-f]+$/i.test(p.trial) &&
        Number.isFinite(p.expiresAt) &&
        (p.expiresAt === 0 || p.expiresAt > Date.now())
    );
}

function validHandoffPayload(p) {
    return (
        p &&
        typeof p === 'object' &&
        typeof p.contest === 'string' &&
        /^[A-Za-z0-9_-]+$/.test(p.contest) &&
        typeof p.task === 'string' &&
        /^[A-Za-z0-9_-]+$/.test(p.task) &&
        typeof p.language_id === 'string' &&
        p.language_id.length > 0 &&
        p.language_id.length <= 32 &&
        typeof p.language_name === 'string' &&
        p.language_name.length > 0 &&
        p.language_name.length <= 128 &&
        typeof p.source === 'string' &&
        p.source.length <= HANDOFF_MAX_SOURCE &&
        typeof p.source_sha256 === 'string' &&
        /^[0-9a-f]{64}$/.test(p.source_sha256) &&
        (p.expected_account === undefined ||
            p.expected_account === null ||
            (typeof p.expected_account === 'string' &&
                /^[A-Za-z0-9_-]+$/.test(p.expected_account)))
        // Draft keep/replace is decided by the user inside this page
        // on this document (#935 re-audit). Older bridges may still
        // send `allow_replace`/`expected_draft_sha256`; they are
        // ignored here and can never widen what the fill overwrites.
    );
}

// Claims the trial and returns the payload, or null when the trial
// is gone/already claimed/unreachable — none of those are ackable
// (ack requires the Claimed state this claim creates).
async function claimHandoff(pairing) {
    try {
        const response = await fetch(
            `http://127.0.0.1:${pairing.port}/submit/handoff/claim`,
            {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Authorization: `Bearer ${pairing.token}`,
                },
                body: JSON.stringify({ trial: pairing.trial }),
                signal: AbortSignal.timeout(HANDOFF_FETCH_TIMEOUT_MS),
            }
        );
        if (response.status !== 200) {
            console.warn(
                `[atc-handoff] claim rejected with HTTP ${response.status}`
            );
            return null;
        }
        const payload = await response.json().catch(() => null);
        return validHandoffPayload(payload) ? payload : null;
    } catch (error) {
        console.warn('[atc-handoff] claim failed; bridge unreachable', error);
        return null;
    }
}

// Reports the terminal outcome. Best-effort: a lost ack leaves the
// CLI polling until the bridge TTL, which surfaces as a timeout —
// never as a false "prepared".
async function ackHandoff(pairing, outcome) {
    const result = HANDOFF_RESULTS.has(outcome && outcome.result)
        ? outcome.result
        : 'error';
    const body = { trial: pairing.trial, result };
    if (typeof outcome.source_sha256 === 'string') {
        body.source_sha256 = outcome.source_sha256;
    }
    if (
        typeof outcome.draft_sha256 === 'string' &&
        /^[0-9a-f]{64}$/.test(outcome.draft_sha256)
    ) {
        body.draft_sha256 = outcome.draft_sha256;
    }
    if (typeof outcome.detail === 'string' && outcome.detail) {
        body.detail = outcome.detail.slice(0, 200);
    }
    try {
        await fetch(
            `http://127.0.0.1:${pairing.port}/submit/handoff/ack`,
            {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Authorization: `Bearer ${pairing.token}`,
                },
                body: JSON.stringify(body),
                signal: AbortSignal.timeout(HANDOFF_FETCH_TIMEOUT_MS),
            }
        );
    } catch (error) {
        console.warn('[atc-handoff] ack failed', error);
    }
}

// Account gate, mirroring `account_from_settings` on the Rust side:
// the first `/users/{name}` link on `/settings` is the signed-in
// handle. Anonymous sessions are redirected to /login, so a
// non-/settings landing URL means "not signed in". When the CLI
// supplied `expected`, the observed handle must match — a wrong
// account must never receive the fill.
async function handoffAccountCheck(expected) {
    let response;
    try {
        response = await fetch('https://atcoder.jp/settings', {
            credentials: 'include',
            redirect: 'follow',
            signal: AbortSignal.timeout(HANDOFF_FETCH_TIMEOUT_MS),
        });
    } catch {
        return { ok: false, result: 'error', detail: 'settings check unreachable' };
    }
    if (!response.ok) {
        return { ok: false, result: 'error', detail: `settings check HTTP ${response.status}` };
    }
    let finalPath = '';
    try {
        finalPath = new URL(response.url).pathname;
    } catch {
        return { ok: false, result: 'error', detail: 'settings check bad URL' };
    }
    if (finalPath === '/login' || finalPath.startsWith('/login')) {
        return { ok: false, result: 'mismatch', detail: 'not signed in' };
    }
    const html = await response.text().catch(() => '');
    const match = /href\s*=\s*["'][^"']*\/users\/([A-Za-z0-9_-]+)/.exec(html);
    const handle = match ? match[1] : null;
    if (expected) {
        if (!handle) {
            return { ok: false, result: 'mismatch', detail: 'account unverifiable' };
        }
        if (handle !== expected && handle.toLowerCase() !== expected.toLowerCase()) {
            return { ok: false, result: 'mismatch', detail: 'signed-in account differs' };
        }
    }
    return { ok: true };
}

// Serialized into the submit page's MAIN world by
// chrome.scripting.executeScript — must stay self-contained: no
// closure references, no chrome.* APIs, no atc globals. Returns a
// plain `{result, detail?, source_sha256?, draft_sha256?}` object
// and never throws page data back.
//
// Flow (#935 re-audit):
//   1. Resolve and validate the live form (fresh queries every
//      time — change handlers may swap elements, so no element
//      reference is ever held across an await or a change event).
//   2. Read the draft. `empty`/`same` proceed; `different` opens an
//      in-page keep/replace/cancel confirmation bound to this
//      document and trial — the CLI/TUI never re-runs the submit.
//   3. Before every write, synchronously re-read the draft and
//      require it to equal the decision snapshot; after the
//      task/language change events, re-resolve the form and apply
//      the same check again. Any drift stops with nothing
//      overwritten (`draft_changed`/`draft_exists`).
//   4. Re-resolve once more for read-back verification, so `filled`
//      always describes the *current* DOM, never a stale element.
//   5. On any post-write failure, fields still holding exactly what
//      this function wrote are restored to their pre-write values —
//      a draft is never lost to a mid-change abort.
//
// Source identity is LF-normalized everywhere: the payload source,
// the current draft, and the read-back value are all compared and
// hashed after `\r\n?` → `\n`, so a Windows CRLF file and an LF
// editor draft are the same bytes. The normalized text is what gets
// written, keeping read-back and `source_sha256` consistent.
// It never touches the submit control, never clicks anything.
async function atcSubmitHandoffFill(payload) {
    const out = (result, extra) => Object.assign({ result }, extra || {});
    const norm = (s) => String(s ?? '').replace(/\s+/g, ' ').trim();
    const normalizeSource = (s) => String(s ?? '').replace(/\r\n?/g, '\n');
    const sha256Hex = async (text) => {
        const digest = await crypto.subtle.digest(
            'SHA-256',
            new TextEncoder().encode(text)
        );
        return Array.from(new Uint8Array(digest))
            .map((b) => b.toString(16).padStart(2, '0'))
            .join('');
    };
    const sleep = () => new Promise((resolve) => setTimeout(resolve, 0));
    const payloadSource = normalizeSource(payload.source);
    const confirmTimeoutMs = Math.min(
        Math.max(Number(payload.confirm_timeout_ms) || 120000, 1000),
        600000
    );
    // An element counts as live unless the DOM explicitly reports it
    // detached (`isConnected === false`); minimal DOMs without the
    // property are treated as connected.
    const isLive = (el) => !!el && el.isConnected !== false;
    const qsa = (root, sel) =>
        typeof root.querySelectorAll === 'function'
            ? Array.from(root.querySelectorAll(sel))
            : (() => {
                  const one = root.querySelector(sel);
                  return one ? [one] : [];
              })();

    // --- in-page draft confirmation --------------------------------
    // Shows a small atc dialog on the official page and resolves
    // 'keep' | 'replace' | 'cancel'. Bound to this document: a newer
    // injection settles the previous prompt as 'cancel', and the
    // timeout keeps the draft (the safe default). Buttons disable
    // on first choice so double clicks cannot double-resolve.
    function confirmDraftReplace(info) {
        return new Promise((resolve) => {
            const doc = document;
            if (
                window.__atcHandoffConfirm &&
                typeof window.__atcHandoffConfirm.settle === 'function'
            ) {
                try {
                    window.__atcHandoffConfirm.settle('cancel');
                } catch {
                    // previous prompt already gone
                }
            }
            const el = (tag, text, css) => {
                const node = doc.createElement(tag);
                if (text !== undefined) node.textContent = text;
                if (css) node.style.cssText = css;
                return node;
            };
            const host = el(
                'div',
                undefined,
                'position:fixed;right:16px;bottom:16px;z-index:2147483647;' +
                    'max-width:360px;background:#ffffff;color:#242424;' +
                    'border:1px solid #bbbbbb;border-radius:8px;padding:12px 14px;' +
                    'font:13px/1.55 sans-serif;box-shadow:0 4px 16px rgba(0,0,0,.25)'
            );
            host.setAttribute('role', 'dialog');
            host.setAttribute('aria-label', 'atc submit preparation');
            host.appendChild(
                el(
                    'div',
                    'atc — 提出準備の確認',
                    'font-weight:bold;margin-bottom:6px'
                )
            );
            host.appendChild(
                el(
                    'div',
                    '公式フォームに保存済みソースと異なる下書きがあります。\n' +
                        `対象: ${info.contest}/${info.task} ・ 言語: ${info.language}\n` +
                        'atc は送信しません。「置き換える」を選ぶと、このフォームを準備します。',
                    'white-space:pre-wrap;margin-bottom:8px'
                )
            );
            host.appendChild(
                el(
                    'div',
                    '操作がない場合は下書きを残して中止します',
                    'font-size:11px;opacity:.65;margin-bottom:8px'
                )
            );
            const row = el('div', undefined, 'display:flex;gap:8px;justify-content:flex-end');
            const mkBtn = (label, primary) =>
                el(
                    'button',
                    label,
                    'padding:4px 10px;cursor:pointer;border-radius:4px;border:1px solid #888;' +
                        (primary
                            ? 'background:#c0392b;color:#fff;border-color:#c0392b'
                            : 'background:#f5f5f5;color:#242424')
                );
            const bKeep = mkBtn('下書きを残す', false);
            const bReplace = mkBtn('保存済みソースで置き換える', true);
            const bCancel = mkBtn('キャンセル', false);
            for (const b of [bKeep, bReplace, bCancel]) {
                b.setAttribute('type', 'button');
                row.appendChild(b);
            }
            host.appendChild(row);
            let settled = false;
            const cleanup = () => {
                clearTimeout(timer);
                try {
                    host.remove();
                } catch {
                    try {
                        if (host.parentNode) host.parentNode.removeChild(host);
                    } catch {
                        // already detached
                    }
                }
                try {
                    delete window.__atcHandoffConfirm;
                } catch {
                    window.__atcHandoffConfirm = undefined;
                }
            };
            const settle = (value) => {
                if (settled) return;
                settled = true;
                for (const b of [bKeep, bReplace, bCancel]) {
                    try {
                        b.disabled = true;
                    } catch {
                        // non-form button mock
                    }
                }
                cleanup();
                resolve(value);
            };
            const timer = setTimeout(() => settle('keep'), info.timeoutMs);
            // Only a trusted click *on the dialog's own buttons* can
            // settle the confirmation. Page-wide keyboard input is
            // never an approval: typing 'r' into the source editor
            // must not replace the draft (#935 re-audit R3). The
            // externally reachable handle may only keep or cancel —
            // never replace.
            const trusted = (ev) => !!ev && ev.isTrusted === true;
            bKeep.addEventListener('click', (ev) => {
                if (trusted(ev)) settle('keep');
            });
            bReplace.addEventListener('click', (ev) => {
                if (trusted(ev)) settle('replace');
            });
            bCancel.addEventListener('click', (ev) => {
                if (trusted(ev)) settle('cancel');
            });
            window.__atcHandoffConfirm = {
                settle: (v) => settle(v === 'cancel' ? 'cancel' : 'keep'),
            };
            const mount = doc.body || doc.documentElement || doc;
            mount.appendChild(host);
            try {
                bKeep.focus();
            } catch {
                // focus is best-effort
            }
        });
    }

    // --- form resolution ---------------------------------------------
    // Every call re-queries the live DOM. Returns {ok:false, detail}
    // or {ok:true, form, taskSelect, taskInput, langSelect,
    // aceEditor, textareas}.
    function resolveForm() {
        const doc = document;
        const fail = (detail) => ({ ok: false, detail });
        const langSelects = qsa(
            doc,
            "select[name='data.LanguageId']:not([disabled])"
        );
        if (langSelects.length !== 1) {
            return fail('submit language select missing or ambiguous');
        }
        const langSelect = langSelects[0];
        if (!isLive(langSelect)) {
            return fail('submit language select is detached');
        }
        const form = langSelect.closest('form');
        if (!form || !isLive(form)) {
            return fail('submit form not found');
        }
        const taskSelects = qsa(
            form,
            "select[name='data.TaskScreenName']:not([disabled])"
        ).filter(isLive);
        const taskInputs = qsa(
            form,
            "input[name='data.TaskScreenName']:not([disabled])"
        ).filter(isLive);
        let taskSelect = null;
        let taskInput = null;
        if (taskSelects.length === 1 && taskInputs.length === 0) {
            taskSelect = taskSelects[0];
        } else if (taskSelects.length === 0 && taskInputs.length === 1) {
            taskInput = taskInputs[0];
        } else {
            return fail('task control missing or ambiguous');
        }
        // Source controls must belong to the same submit form as the
        // task/language controls — a same-selector field in an
        // unrelated form is never a submit target (#935 re-audit).
        const inForm = (node) => {
            try {
                return (
                    typeof form.contains === 'function' &&
                    form.contains(node)
                );
            } catch {
                return false;
            }
        };
        const aceEditor = (() => {
            const ace = window.ace;
            if (!ace) return null;
            const usable = (ed, host) =>
                ed &&
                typeof ed.getValue === 'function' &&
                typeof ed.setValue === 'function' &&
                (ed.container
                    ? inForm(ed.container)
                    : host
                      ? inForm(host)
                      : false);
            const editors = Array.isArray(ace.editors) ? ace.editors : [];
            const live = editors.find((e) => usable(e));
            if (live) return live;
            // Hosts that never populate ace.editors (AtCoder's build
            // leaves it undefined) still expose the live editor
            // non-destructively: ace stores it on the rendered
            // container's `env`, and the page may also keep it in
            // jQuery data on the source textarea. ace.edit() is a
            // factory, not a lookup — calling it re-renders the
            // container and destroys the editor the user is editing.
            const roots = qsa(form, '.ace_editor');
            for (const root of roots) {
                const ed = root && root.env ? root.env.editor : null;
                if (usable(ed, root)) return ed;
            }
            const jq = window.jQuery || window.$;
            if (jq && typeof jq.fn !== 'undefined') {
                for (const ta of qsa(form, 'textarea')) {
                    try {
                        const ed = jq(ta).data('editor');
                        if (usable(ed, ta)) return ed;
                    } catch {
                        // next textarea
                    }
                }
            }
            return null;
        })();
        const textareas = qsa(
            form,
            "textarea[name='sourceCode'], textarea#sourceCode, textarea#plain-textarea"
        ).filter(isLive);
        if (!aceEditor && textareas.length === 0) {
            return fail('source control missing');
        }
        return {
            ok: true,
            form,
            taskSelect,
            taskInput,
            langSelect,
            aceEditor,
            textareas,
        };
    }

    // Option-level validation on a resolved form: the bound task and
    // language must still be uniquely present and labeled correctly.
    function optionsValid(st) {
        if (st.taskSelect) {
            const matches = Array.from(st.taskSelect.options || []).filter(
                (o) => o.value === payload.task
            );
            if (matches.length !== 1) return false;
        } else if (norm(st.taskInput.value) !== payload.task) {
            return false;
        }
        const langMatches = Array.from(st.langSelect.options || []).filter(
            (o) => o.value === payload.language_id && !o.disabled
        );
        return (
            langMatches.length === 1 &&
            norm(langMatches[0].text) === norm(payload.language_name)
        );
    }

    // The task/language controls must hold the requested values, not
    // merely offer them as options — checked after preparation writes.
    function taskMatches(st) {
        return st.taskSelect
            ? st.taskSelect.value === payload.task
            : norm(st.taskInput.value) === payload.task;
    }

    // An element counts as a visible source editor unless the DOM
    // explicitly hides it. AtCoder keeps the plain-textarea mirror
    // hidden while Ace is active and hides the Ace container while
    // plain editing is active; the visible control is the draft the
    // user is actually editing.
    function elementShown(el) {
        if (!el || el.isConnected === false || el.hidden === true) {
            return false;
        }
        const style = el.style;
        if (
            style &&
            (style.display === 'none' ||
                style.visibility === 'hidden' ||
                style.visibility === 'collapse')
        ) {
            return false;
        }
        if (typeof getComputedStyle === 'function') {
            try {
                const computed = getComputedStyle(el);
                if (
                    computed &&
                    (computed.display === 'none' ||
                        computed.visibility === 'hidden' ||
                        computed.visibility === 'collapse')
                ) {
                    return false;
                }
            } catch {
                // computed style is best-effort; inline checks stand
            }
        }
        return true;
    }

    // Every writable source control as {get, set, shown} pairs over
    // the resolved element set — used for draft identity, the guarded
    // write, and read-back verification. Ace and the plain-textarea
    // mirror may legitimately hold different bytes (the mirror is
    // only synchronized on submit or editor toggles), so guards
    // compare draft *values*, never require every control to equal
    // the primary editor (#935 real-form re-audit).
    function sourceControls(st) {
        const controls = [];
        if (st.aceEditor) {
            controls.push({
                shown: elementShown(st.aceEditor.container || st.aceEditor),
                get: () => st.aceEditor.getValue(),
                set: (v) => st.aceEditor.setValue(v, -1),
            });
        }
        for (const ta of st.textareas) {
            controls.push({
                shown: elementShown(ta),
                get: () => ta.value,
                set: (v) => {
                    ta.value = v;
                    ta.dispatchEvent(new Event('input', { bubbles: true }));
                    ta.dispatchEvent(new Event('change', { bubbles: true }));
                },
            });
        }
        return controls;
    }

    // Reads the authoritative draft: the visible editor first, then
    // the remaining controls in resolution order. A hidden mirror is
    // never allowed to mask the editor the user is editing.
    function readSource(st) {
        const controls = sourceControls(st);
        const ordered = controls
            .filter((c) => c.shown)
            .concat(controls.filter((c) => !c.shown));
        for (const c of ordered) {
            try {
                const value = c.get();
                if (typeof value === 'string') return value;
            } catch {
                // try the next control
            }
        }
        return '';
    }

    // The controls that determine the draft identity: every visible
    // source editor, or all controls when visibility cannot be
    // determined. Hidden mirrors are synchronized on write but do
    // not create a draft of their own.
    function relevantControls(st) {
        const controls = sourceControls(st);
        const shown = controls.filter((c) => c.shown);
        return shown.length > 0 ? shown : controls;
    }

    // Distinct non-empty draft values, sorted for a stable identity.
    // Empty mirrors do not create a draft; any non-empty value does.
    function draftValues(st) {
        const values = [];
        for (const c of relevantControls(st)) {
            try {
                const value = normalizeSource(c.get());
                if (value !== '' && !values.includes(value)) {
                    values.push(value);
                }
            } catch {
                // unreadable control: not part of the draft identity
            }
        }
        return values.sort();
    }

    function sameDraftValues(a, b) {
        return a.length === b.length && a.every((v, i) => v === b[i]);
    }

    function draftIdentity(values) {
        return values.length === 1 ? values[0] : JSON.stringify(values);
    }

    // Writes the payload to every resolved source control and returns
    // the per-control previous bytes. On a mid-write failure only the
    // controls already written are put back — never the whole form.
    function writeSource(st, text) {
        const written = [];
        try {
            for (const c of sourceControls(st)) {
                const prev = c.get();
                c.set(text);
                written.push({ c, prev });
            }
        } catch (error) {
            restoreSource(written);
            throw error;
        }
        return written;
    }

    // Restores only the source controls this run actually wrote, each
    // to its own previous bytes, and only while it still holds the
    // payload — content that changed again underneath is left alone.
    function restoreSource(written) {
        for (const w of written) {
            try {
                if (normalizeSource(w.c.get()) === payloadSource) {
                    w.c.set(w.prev);
                }
            } catch {
                // best-effort per control
            }
        }
    }

    // Restores the task/language controls this run may have changed.
    // AtCoder swaps the named language select when the task changes,
    // so restoration re-resolves after the task write and only then
    // puts the original language back on the select that belongs to
    // the original task. Source controls are handled separately by
    // restoreSource, which is only invoked for controls the write
    // actually touched — a pre-write guard failure must never rewrite
    // source fields that already held the payload or a third value
    // (#935 re-audit R1).
    async function restoreTaskLang(st, origTask, origLang) {
        try {
            let cur = st && st.ok ? st : resolveForm();
            // Compare-and-restore: only revert a control that still
            // holds the value this attempt wrote. A third value — a
            // later page-side selection — is never overwritten.
            if (
                cur.taskSelect &&
                cur.taskSelect.value !== origTask &&
                cur.taskSelect.value === payload.task
            ) {
                cur.taskSelect.value = origTask;
                cur.taskSelect.dispatchEvent(
                    new Event('change', { bubbles: true })
                );
                await sleep();
                const next = resolveForm();
                if (next.ok) cur = next;
            }
            if (
                cur.taskInput &&
                cur.taskInput.value !== origTask &&
                norm(cur.taskInput.value) === payload.task
            ) {
                cur.taskInput.value = origTask;
                cur.taskInput.dispatchEvent(
                    new Event('change', { bubbles: true })
                );
            }
            if (
                cur.langSelect &&
                cur.langSelect.value !== origLang &&
                cur.langSelect.value === payload.language_id
            ) {
                cur.langSelect.value = origLang;
                cur.langSelect.dispatchEvent(
                    new Event('change', { bubbles: true })
                );
            }
        } catch {
            // restore is best-effort; the reported error stands
        }
    }

    try {
        // The claimed hash must match the normalized payload itself —
        // read-back verification is meaningless otherwise.
        if ((await sha256Hex(payloadSource)) !== payload.source_sha256) {
            return out('error', {
                detail: 'payload source_sha256 does not match the source',
            });
        }
        // --- Phase 1: resolve + validate, write nothing -------------
        const expectedPath = '/contests/' + payload.contest + '/submit';
        const path = window.location ? window.location.pathname || '' : '';
        if (path !== expectedPath && path !== expectedPath + '/') {
            return out('mismatch', { detail: 'page is not the official submit page' });
        }
        let st = resolveForm();
        if (!st.ok) {
            return out('mismatch', { detail: st.detail });
        }
        if (!optionsValid(st)) {
            return out('mismatch', {
                detail: 'task or language option missing or ambiguous',
            });
        }
        // Draft decision over the relevant source controls. Empty
        // mirrors do not create a draft, but any non-empty value in
        // the editor the user can see is part of the identity the
        // user approves or keeps.
        const draftVals = draftValues(st);
        const draftState =
            draftVals.length === 0
                ? 'empty'
                : draftVals.length === 1 && draftVals[0] === payloadSource
                  ? 'same'
                  : 'different';
        if (draftState === 'different') {
            const draftSha = await sha256Hex(draftIdentity(draftVals));
            // The user decides keep/replace/cancel inside this page,
            // on this document — never via a CLI/TUI re-submit.
            const choice = await confirmDraftReplace({
                contest: payload.contest,
                task: payload.task,
                language: payload.language_name,
                timeoutMs: confirmTimeoutMs,
            });
            if (choice === 'cancel') {
                return out('cancelled', {
                    detail: 'cancelled at the in-page draft confirmation',
                });
            }
            if (choice !== 'replace') {
                return out('draft_exists', {
                    draft_sha256: draftSha,
                    detail:
                        'form already contains different source; draft kept, nothing was changed',
                });
            }
            // Replacement approved in-page: re-resolve and require the
            // whole draft identity to be unchanged, checked
            // synchronously — any edit during the prompt fails closed.
            const st2 = resolveForm();
            if (!st2.ok) {
                return out('error', { detail: st2.detail });
            }
            if (!optionsValid(st2)) {
                return out('mismatch', {
                    detail: 'form changed during draft confirmation',
                });
            }
            const nowVals = draftValues(st2);
            if (!sameDraftValues(nowVals, draftVals)) {
                return out('draft_changed', {
                    draft_sha256: await sha256Hex(draftIdentity(nowVals)),
                    detail:
                        'draft changed during confirmation; nothing was overwritten',
                });
            }
            st = st2;
        }
        // The draft values every later check compares against. This
        // is a set, not a single primary string: the visible editor
        // and the hidden submit mirror may legitimately differ.
        const approvedDraftValues = draftVals;
        // --- Phase 2: guarded writes ---------------------------------
        // Snapshot the original control values for failure restore.
        const origTask = st.taskSelect
            ? st.taskSelect.value
            : st.taskInput.value;
        const origLang = st.langSelect.value;
        // Immediately before touching anything, require the draft
        // identity to still equal the decision snapshot (closes the
        // async window between the phase-1 read and the first write).
        const beforeWriteVals = draftValues(st);
        if (!sameDraftValues(beforeWriteVals, approvedDraftValues)) {
            return out('draft_changed', {
                draft_sha256: await sha256Hex(draftIdentity(beforeWriteVals)),
                detail: 'draft changed before write; nothing was overwritten',
            });
        }
        // Prepare task first, then language: AtCoder swaps the named
        // language select when the task changes, so the language write
        // must target the select resolved after the task write. Each
        // stage re-resolves from the live DOM before the next write.
        let stPrep = st;
        if (
            stPrep.taskSelect &&
            stPrep.taskSelect.value !== payload.task
        ) {
            stPrep.taskSelect.value = payload.task;
            stPrep.taskSelect.dispatchEvent(
                new Event('change', { bubbles: true })
            );
            await sleep();
            const stTask = resolveForm();
            if (!stTask.ok || !optionsValid(stTask)) {
                await restoreTaskLang(
                    stTask.ok ? stTask : stPrep,
                    origTask,
                    origLang
                );
                return out('error', {
                    detail: stTask.ok
                        ? 'form changed during task preparation'
                        : stTask.detail,
                });
            }
            stPrep = stTask;
        }
        if (stPrep.langSelect.value !== payload.language_id) {
            stPrep.langSelect.value = payload.language_id;
            stPrep.langSelect.dispatchEvent(
                new Event('change', { bubbles: true })
            );
        }
        // Change handlers may replace form elements or rewrite the
        // source: let them run, then re-resolve from the live DOM.
        await sleep();
        const st3 = resolveForm();
        if (
            !st3.ok ||
            !optionsValid(st3) ||
            !taskMatches(st3) ||
            st3.langSelect.value !== payload.language_id
        ) {
            // The source was never written on this path: restore only
            // the task/language controls, never source fields.
            await restoreTaskLang(st3.ok ? st3 : stPrep, origTask, origLang);
            return out('error', {
                detail: st3.ok
                    ? 'form changed during preparation'
                    : st3.detail,
            });
        }
        // Draft guard before the source write: every relevant source
        // control must be empty, already hold the payload, or hold one
        // of the draft values the user saw and approved. A new third
        // value means unknown content appeared — never overwrite it.
        // Empty is always safe to fill because it holds no user bytes.
        const guard = relevantControls(st3).map((c) =>
            normalizeSource(c.get())
        );
        const drift = guard.find(
            (v) =>
                v !== '' &&
                v !== payloadSource &&
                !approvedDraftValues.includes(v)
        );
        if (drift !== undefined) {
            // Pre-write refusal: nothing on the source controls was
            // touched, so only task/language may need restoring.
            await restoreTaskLang(st3, origTask, origLang);
            return out('draft_changed', {
                draft_sha256: await sha256Hex(drift),
                detail:
                    'source changed during preparation; nothing was overwritten',
            });
        }
        // Write unconditionally: a draft that only compares equal
        // after LF normalization (e.g. CRLF) is still rewritten so
        // every control holds the exact saved bytes.
        const writtenControls = writeSource(st3, payloadSource);
        // --- Phase 3: verify against the live DOM --------------------
        await sleep();
        const st4 = resolveForm();
        if (!st4.ok || !optionsValid(st4)) {
            await restoreTaskLang(st4.ok ? st4 : st3, origTask, origLang);
            restoreSource(writtenControls);
            return out('error', {
                detail: st4.ok
                    ? 'form changed during verification'
                    : st4.detail,
            });
        }
        const taskOk = st4.taskSelect
            ? st4.taskSelect.value === payload.task
            : norm(st4.taskInput.value) === payload.task;
        const langOk = st4.langSelect.value === payload.language_id;
        const controls4 = sourceControls(st4);
        const written = normalizeSource(readSource(st4));
        const allWritten = controls4.every(
            (c) => normalizeSource(c.get()) === payloadSource
        );
        if (!taskOk || !langOk || !allWritten || written !== payloadSource) {
            await restoreTaskLang(st4, origTask, origLang);
            restoreSource(writtenControls);
            return out('error', {
                detail: 'post-write verification failed; previous values restored',
            });
        }
        const sha = await sha256Hex(written);
        // The digest await is the last async boundary: re-resolve the
        // live form once more and require every check to still hold
        // before reporting filled. An edit landing during the hash
        // must fail closed with the user's content preserved
        // (#935 re-audit R2).
        const st5 = resolveForm();
        const finalOk =
            st5.ok &&
            optionsValid(st5) &&
            (st5.taskSelect
                ? st5.taskSelect.value === payload.task
                : norm(st5.taskInput.value) === payload.task) &&
            st5.langSelect.value === payload.language_id &&
            normalizeSource(readSource(st5)) === payloadSource &&
            sourceControls(st5).every(
                (c) => normalizeSource(c.get()) === payloadSource
            );
        if (!finalOk) {
            await restoreTaskLang(st5.ok ? st5 : st4, origTask, origLang);
            restoreSource(writtenControls);
            return out('error', {
                detail: 'post-write verification failed; previous values restored',
            });
        }
        return out('filled', { source_sha256: sha });
    } catch (error) {
        return out('error', {
            detail: `fill failed: ${String(error && error.message ? error.message : error).slice(0, 120)}`,
        });
    }
}

async function runHandoff(pairing, sender) {
    const payload = await claimHandoff(pairing);
    if (!payload) {
        return;
    }
    // The pairing fragment can land on any atcoder.jp page (a stale
    // tab, a copied URL): only the official submit page for *this*
    // contest may receive the fill, pinned to the exact document
    // that relayed the fragment.
    const senderUrl = sender && typeof sender.url === 'string' ? sender.url : '';
    let senderParsed = null;
    try {
        senderParsed = new URL(senderUrl);
    } catch {
        senderParsed = null;
    }
    const expectedPath = `/contests/${payload.contest}/submit`;
    const onTarget =
        senderParsed &&
        senderParsed.origin === 'https://atcoder.jp' &&
        (senderParsed.pathname === expectedPath ||
            senderParsed.pathname === expectedPath + '/') &&
        sender &&
        sender.frameId === 0 &&
        sender.tab &&
        Number.isInteger(sender.tab.id) &&
        typeof sender.documentId === 'string' &&
        sender.documentId.length > 0;
    let outcome;
    if (!onTarget) {
        outcome = {
            result: 'mismatch',
            detail: 'handoff URL did not land on the official submit page',
        };
    } else {
        const account = await handoffAccountCheck(payload.expected_account);
        if (!account.ok) {
            outcome = { result: account.result, detail: account.detail };
        } else {
            try {
                const results = await chrome.scripting.executeScript({
                    target: {
                        tabId: sender.tab.id,
                        documentIds: [sender.documentId],
                    },
                    world: 'MAIN',
                    func: atcSubmitHandoffFill,
                    args: [payload],
                });
                const result =
                    results && results[0] ? results[0].result : null;
                outcome =
                    result && typeof result === 'object'
                        ? result
                        : { result: 'error', detail: 'no fill result' };
            } catch (error) {
                console.warn('[atc-handoff] fill injection failed', error);
                outcome = { result: 'error', detail: 'form injection failed' };
            }
        }
    }
    await ackHandoff(pairing, outcome);
}

// --- messages ------------------------------------------------------------

chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
    if (!message || typeof message !== 'object') {
        return false;
    }
    if (message.type === 'atc-login-pairing') {
        const port = Number(message.port);
        const token = typeof message.token === 'string' ? message.token : '';
        const trial = typeof message.trial === 'string' ? message.trial.toLowerCase() : '';
        // `trial` is the per-attempt import capability minted by the
        // bridge: without it `/auth/import` is rejected, so a pairing
        // missing one is useless and must not be stored. `tabId` is
        // the sender's tab — the post-import badge lands there, not
        // on whichever tab messaged last.
        if (
            Number.isInteger(port) &&
            port >= 1 &&
            port <= 65535 &&
            /^[0-9a-f]+$/i.test(token) &&
            /^[0-9a-f]+$/i.test(trial)
        ) {
            storeLoginPairing({
                port,
                token: token.toLowerCase(),
                trial,
                expiresAt: Number(message.expiresAt),
                tabId:
                    _sender && _sender.tab && Number.isInteger(_sender.tab.id)
                        ? _sender.tab.id
                        : null,
            }).then(() => attemptDelivery());
        }
        sendResponse({ ok: true });
        return false;
    }
    if (message.type === 'atc-login-attempt') {
        attemptDelivery();
        sendResponse({ ok: true });
        return false;
    }
    if (message.type === 'atc-fetch') {
        return fetchProxy(message, _sender, sendResponse);
    }
    if (message.type === 'atc-main-module') {
        syncMainModule(_sender, message).catch((error) =>
            console.warn('[atc] main module sync failed', error)
        );
        sendResponse({ ok: true });
        return false;
    }
    if (message.type === 'atc-popup-state') {
        popupState()
            .then(sendResponse)
            .catch(() => sendResponse({ cookieState: 'unknown', statePaired: false }));
        return true;
    }
    if (message.type === 'atc-open-tabs') {
        openTaskTabs(message, _sender, sendResponse);
        return true;
    }
    if (message.type === 'atc-handoff-pairing') {
        const port = Number(message.port);
        const token = typeof message.token === 'string' ? message.token : '';
        const trial =
            typeof message.trial === 'string' ? message.trial.toLowerCase() : '';
        const pairing = {
            port,
            token: token.toLowerCase(),
            trial,
            expiresAt: Number(message.expiresAt),
        };
        if (validHandoffPairing(pairing) && !handoffRuns.has(trial)) {
            handoffRuns.set(trial, 'running');
            runHandoff(pairing, _sender)
                .catch((error) =>
                    console.warn('[atc-handoff] run failed', error)
                )
                .finally(() => handoffRuns.set(trial, 'done'));
        }
        sendResponse({ ok: true });
        return false;
    }
    if (message.type === 'atc-state-pairing') {
        const port = Number(message.port);
        const token = typeof message.token === 'string' ? message.token : '';
        if (
            Number.isInteger(port) &&
            port >= 1 &&
            port <= 65535 &&
            /^[0-9a-f]+$/i.test(token)
        ) {
            // Read-only credential: arms the `/state` poll loop only.

            storeStatePairing(port, token.toLowerCase()).then(() => {
                stateLoop({ port, token: token.toLowerCase() });
            });
        }
        sendResponse({ ok: true });
        return false;
    }
    if (message.type === 'atc-state-query') {
        const senderUrl =
            (_sender && (_sender.url || (_sender.tab && _sender.tab.url))) ||
            '';
        // This message may be the event that woke a cold worker:
        // stateCache is empty until loadStateCache() resolves, so
        // answering synchronously would drop the persisted
        // last-known snapshot entirely. Wait for the restore — the
        // channel stays open via the `true` return.
        const answer = () => {
            try {
                if (senderUrl.startsWith('chrome-extension://')) {
                    // Extension pages (popup/options) are the explicit
                    // all-projects selection surface.
                    const projectId =
                        typeof message.projectId === 'string'
                            ? message.projectId
                            : null;
                    stateQuery(sendResponse, projectId);
                } else {
                    const scope = senderScope(senderUrl);
                    if (!scope) {
                        // Non-contest AtCoder pages (or non-AtCoder
                        // senders) get an empty scope — never the full
                        // projection.
                        sendResponse({ ok: true, scope: null, entries: [] });
                    } else {
                        scopedStateQuery(sendResponse, scope);
                    }
                }
            } catch {
                sendResponse({ ok: false });
            }
        };
        stateCacheReady.then(answer, answer);
        return true;
    }
    return false;
});

if (chrome.alarms) {
    try {
        chrome.alarms.create(KEEPALIVE_ALARM, { periodInMinutes: 1 });
        chrome.alarms.onAlarm.addListener((alarm) => {
            if (alarm && alarm.name === KEEPALIVE_ALARM) {
                startStatePolling();
                return;
            }
            // Auth-badge restore backup: `atc-badge-<tabId>` fires
            // even if the worker died before its setTimeout ran.
            const m = alarm && /^atc-badge-(\d+)$/.exec(alarm.name || '');
            if (m) {
                badgeFor(Number(m[1]));
            }
        });
    } catch (error) {
        console.warn('[atc-state] cannot create keepalive alarm', error);
    }
}
chrome.runtime.onStartup?.addListener?.(startStatePolling);
chrome.runtime.onInstalled?.addListener?.(() => {
    chrome.storage.local.remove('atc.service.pairings').catch(() => {});
    startStatePolling();
});
// Restoring the persisted snapshot is async; `atc-state-query`
// awaits this before reading stateCache so a message that woke the
// worker cannot observe the pre-restore empty map.
const stateCacheReady = loadStateCache();
stateCacheReady.then(startStatePolling);
