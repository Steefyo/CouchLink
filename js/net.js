// CouchLink networking.
//
// The TV is the host and owns all game state. Phones are thin controllers:
// they send actions and render whatever the host tells them.
//
// Two transports share one interface:
//  - PeerJS (default): WebRTC data channels, brokered by the free PeerJS
//    cloud server. Works on a static host like GitHub Pages.
//  - Local (?local=1): BroadcastChannel between tabs of one browser.
//    Handy for development and automated tests; no network needed.

const PREFIX = 'couchlink-';

export function useLocalTransport() {
  return new URLSearchParams(location.search).has('local');
}

// ---------------------------------------------------------------- host side

/**
 * Open a room. Calls back with connection objects:
 *   onConnection(conn)  conn = { id, send(msg), onMessage(fn), onClose(fn) }
 * Returns a promise resolving to { room, close() }. Rejects with an error
 * whose .type is 'unavailable-id' when the code is already in use.
 */
export function hostRoom(room, { onConnection, onError }) {
  return useLocalTransport()
    ? hostLocal(room, onConnection)
    : hostPeer(room, onConnection, onError);
}

function hostPeer(room, onConnection, onError) {
  return new Promise((resolve, reject) => {
    const peer = new Peer(PREFIX + room, { debug: 1 });
    let opened = false;
    peer.on('open', () => {
      opened = true;
      resolve({ room, close: () => peer.destroy() });
    });
    peer.on('connection', (dc) => {
      const conn = wrapPeerConn(dc);
      dc.on('open', () => onConnection(conn));
    });
    peer.on('disconnected', () => {
      // Lost the broker (not the phones). Reconnect so new phones can join.
      setTimeout(() => !peer.destroyed && peer.reconnect(), 1500);
    });
    peer.on('error', (err) => {
      if (!opened) { peer.destroy(); reject(err); }
      else onError?.(err);
    });
  });
}

function wrapPeerConn(dc) {
  const msgFns = [], closeFns = [];
  dc.on('data', (d) => msgFns.forEach((f) => f(d)));
  dc.on('close', () => closeFns.forEach((f) => f()));
  dc.on('error', () => closeFns.forEach((f) => f()));
  return {
    id: dc.peer,
    send: (m) => { try { if (dc.open) dc.send(m); } catch { /* dropped */ } },
    onMessage: (f) => msgFns.push(f),
    onClose: (f) => closeFns.push(f),
    close: () => dc.close(),
  };
}

function hostLocal(room, onConnection) {
  const ch = new BroadcastChannel(PREFIX + room);
  const conns = new Map();
  ch.onmessage = ({ data }) => {
    if (data.to !== 'host') return;
    if (data.kind === 'hello') {
      const msgFns = [], closeFns = [];
      const conn = {
        id: data.from,
        send: (m) => ch.postMessage({ to: data.from, kind: 'msg', m }),
        onMessage: (f) => msgFns.push(f),
        onClose: (f) => closeFns.push(f),
        close: () => {},
        _msg: msgFns, _close: closeFns,
      };
      conns.set(data.from, conn);
      ch.postMessage({ to: data.from, kind: 'ack' });
      onConnection(conn);
    } else if (data.kind === 'msg') {
      conns.get(data.from)?._msg.forEach((f) => f(data.m));
    } else if (data.kind === 'bye') {
      conns.get(data.from)?._close.forEach((f) => f());
      conns.delete(data.from);
    }
  };
  return Promise.resolve({ room, close: () => ch.close() });
}

// -------------------------------------------------------------- phone side

/**
 * Connect to a room. Resolves to { send(msg), close() } once open.
 * onMessage(msg) for host messages, onClose() when the link drops.
 */
export function joinRoom(room, { onMessage, onClose }) {
  return useLocalTransport()
    ? joinLocal(room, onMessage, onClose)
    : joinPeer(room, onMessage, onClose);
}

function joinPeer(room, onMessage, onClose) {
  return new Promise((resolve, reject) => {
    const peer = new Peer({ debug: 1 });
    let settled = false;
    const fail = (e) => {
      if (!settled) { settled = true; peer.destroy(); reject(e); }
      else { peer.destroy(); onClose?.(); }
    };
    const timer = setTimeout(() => fail(new Error('timeout')), 12000);
    peer.on('error', fail);
    peer.on('open', () => {
      const dc = peer.connect(PREFIX + room, { reliable: true, serialization: 'json' });
      dc.on('open', () => {
        clearTimeout(timer);
        settled = true;
        resolve({
          send: (m) => { try { if (dc.open) dc.send(m); } catch { /* dropped */ } },
          close: () => peer.destroy(),
        });
      });
      dc.on('data', (d) => onMessage(d));
      dc.on('close', () => { if (settled) { peer.destroy(); onClose?.(); } });
    });
  });
}

function joinLocal(room, onMessage, onClose) {
  return new Promise((resolve, reject) => {
    const ch = new BroadcastChannel(PREFIX + room);
    const me = 'p' + Math.random().toString(36).slice(2, 10);
    const timer = setTimeout(() => reject(new Error('timeout')), 4000);
    ch.onmessage = ({ data }) => {
      if (data.to !== me) return;
      if (data.kind === 'ack') {
        clearTimeout(timer);
        resolve({
          send: (m) => ch.postMessage({ to: 'host', from: me, kind: 'msg', m }),
          close: () => { ch.postMessage({ to: 'host', from: me, kind: 'bye' }); ch.close(); },
        });
      } else if (data.kind === 'msg') onMessage(data.m);
    };
    addEventListener('pagehide', () => ch.postMessage({ to: 'host', from: me, kind: 'bye' }));
    ch.postMessage({ to: 'host', from: me, kind: 'hello' });
  });
}

// ------------------------------------------------------------------ helpers

const CODE_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ'; // no I or O

export function randomRoomCode() {
  let s = '';
  for (let i = 0; i < 4; i++) s += CODE_ALPHABET[Math.floor(Math.random() * CODE_ALPHABET.length)];
  return s;
}

export function normalizeRoomCode(s) {
  return (s || '').toUpperCase().replace(/[^A-Z]/g, '').slice(0, 4);
}
