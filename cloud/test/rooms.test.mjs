// Drives a running `wrangler dev` the way the app does: MPETS_ROOMS=ws://127.0.0.1:8787 node test/rooms.test.mjs
import { createHash, randomBytes } from "node:crypto";
import assert from "node:assert/strict";

const BASE = process.env.MPETS_ROOMS ?? "ws://127.0.0.1:8787";
const K = { CHALLENGE: 1, HELLO: 2, WELCOME: 3, REJECT: 4, MEMBERS: 5, STATUS: 6, CHAT: 7, PING: 12, STATE: 17, CREATE: 25, KICK: 26 };
const FIELD = "\u001f";
const RECORD = "\u001e";

const frame = (kind, to, data = new Uint8Array()) => {
  const body = typeof data === "string" ? new TextEncoder().encode(data) : data;
  const out = new Uint8Array(3 + body.length);
  out.set([kind, 0, to]);
  out.set(body, 3);
  return out;
};
const member = (name, kind, status = "") => ["0", name, kind, status].join(FIELD);
const members = (d) => new TextDecoder().decode(d).split(RECORD).map((r) => r.split(FIELD)).map(([id, name, kind, status]) => ({ id: +id, name, kind, status }));
const proof = (nonce, pin) => createHash("sha256").update(Buffer.concat([Buffer.from(nonce), Buffer.from("MPETS1" + pin)])).digest();

/** One app connected to a room: frames arrive in `inbox`, `next` waits for a matching one. */
function connect(code) {
  const ws = new WebSocket(`${BASE}/room/${code}`);
  ws.binaryType = "arraybuffer";
  const inbox = [];
  const waiters = [];
  let closed = false;
  ws.onmessage = (e) => {
    const d = new Uint8Array(e.data);
    inbox.push({ kind: d[0], from: d[1], to: d[2], data: d.subarray(3) });
    waiters.splice(0).forEach((w) => w());
  };
  ws.onclose = () => {
    closed = true;
    waiters.splice(0).forEach((w) => w());
  };
  const next = async (pred, what = "frame", ms = 4000) => {
    const end = Date.now() + ms;
    for (;;) {
      const i = inbox.findIndex(pred);
      if (i >= 0) return inbox.splice(i, 1)[0];
      if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
      if (closed && !inbox.length) throw new Error(`closed while waiting for ${what}`);
      await new Promise((r) => {
        waiters.push(r);
        setTimeout(r, 100);
      });
    }
  };
  const open = new Promise((r, j) => {
    ws.onopen = r;
    ws.onerror = j;
  });
  return {
    ws,
    next,
    send: (f) => ws.send(f),
    isClosed: () => closed,
    async create(pin, m) {
      await open;
      await next((f) => f.kind === K.CHALLENGE, "challenge");
      ws.send(frame(K.CREATE, 1, pin + FIELD + m));
      return next((f) => f.kind === K.WELCOME || f.kind === K.REJECT, "welcome");
    },
    async join(pin, m) {
      await open;
      const ch = await next((f) => f.kind === K.CHALLENGE, "challenge");
      assert.equal(ch.data.length, 16);
      ws.send(frame(K.HELLO, 1, Buffer.concat([proof(ch.data, pin), Buffer.from(m)])));
      return next((f) => f.kind === K.WELCOME || f.kind === K.REJECT, "welcome");
    },
  };
}

const text = (d) => new TextDecoder().decode(d);
const code = "t" + randomBytes(4).toString("hex");

const host = connect(code);
let r = await host.create("4321", member("Chủ", "mèo", "vui"));
assert.equal(r.kind, K.WELCOME, text(r.data));
assert.equal(r.to, 1);

const taken = connect(code);
r = await taken.create("9999", member("Khác", "chó"));
assert.equal(r.kind, K.REJECT);
assert.match(text(r.data), /đang có người/);

const bad = connect(code);
r = await bad.join("0000", member("Lạ", "chó"));
assert.equal(r.kind, K.REJECT);
assert.match(text(r.data), /PIN/);

const a = connect(code);
r = await a.join("4321", member("An", "người nữ", "khỏe"));
assert.equal(r.kind, K.WELCOME, text(r.data));
assert.equal(r.to, 2);
const b = connect(code);
r = await b.join("4321", member("Bin", "chó"));
assert.equal(r.to, 3);
assert.deepEqual(members(r.data).map((m) => [m.id, m.name, m.kind]), [[1, "Chủ", "mèo"], [2, "An", "người nữ"], [3, "Bin", "chó"]]);
await host.next((f) => f.kind === K.MEMBERS && members(f.data).length === 3, "3 members");

// To everyone but the sender, with `from` set by the room whatever the app put there.
a.send(frame(K.CHAT, 0, "chào cả nhà"));
const c1 = await host.next((f) => f.kind === K.CHAT, "chat at host");
const c2 = await b.next((f) => f.kind === K.CHAT, "chat at b");
assert.equal(c1.from, 2);
assert.equal(text(c2.data), "chào cả nhà");

// To one member only.
b.send(frame(K.STATE, 2, new Uint8Array([1, 2, 3, 4, 5, 6, 7, 1])));
const st = await a.next((f) => f.kind === K.STATE, "state at a");
assert.equal(st.from, 3);
await new Promise((r) => setTimeout(r, 300));
assert.ok(!host.isClosed());

// Unknown kinds are dropped; pings are answered.
a.send(frame(99, 0, "x"));
a.send(frame(K.PING, 1));
await a.next((f) => f.kind === K.PING, "ping answer");

b.send(frame(K.STATUS, 1, "đang ngủ"));
await a.next((f) => f.kind === K.MEMBERS && members(f.data).some((m) => m.id === 3 && m.status === "đang ngủ"), "status");

// Only the creator may send someone away.
a.send(frame(K.KICK, 3));
host.send(frame(K.KICK, 3));
const bye = await b.next((f) => f.kind === K.REJECT, "kick");
assert.match(text(bye.data), /mời bạn ra/);
await a.next((f) => f.kind === K.MEMBERS && members(f.data).length === 2, "2 members");

// The room closes when its creator leaves, and its code is free again.
host.ws.close();
const shut = await a.next((f) => f.kind === K.REJECT, "room closed");
assert.match(text(shut.data), /đóng phòng/);
const late = connect(code);
r = await late.join("4321", member("Muộn", "mèo"));
assert.equal(r.kind, K.REJECT);
assert.match(text(r.data), /không tồn tại/);
const again = connect(code);
r = await again.create("1111", member("Mới", "mèo"));
assert.equal(r.kind, K.WELCOME);
again.ws.close();

// Five wrong PINs shut the address out for a minute.
const lock = "l" + randomBytes(4).toString("hex");
const owner = connect(lock);
await owner.create("2468", member("Chủ", "mèo"));
for (let i = 0; i < 5; i++) {
  r = await connect(lock).join("0000", member("Đoán", "chó"));
  assert.match(text(r.data), /Sai mã PIN/);
}
r = await connect(lock).join("2468", member("Đoán", "chó"));
assert.match(text(r.data), /quá nhiều lần/);
owner.ws.close();

// A room without a PIN is public: listed in the lobby with its head count, until its creator leaves.
const HTTP = BASE.replace(/^ws/, "http");
const listed = async () =>
  (await (await fetch(`${HTTP}/rooms`)).text())
    .split(RECORD)
    .filter(Boolean)
    .map((r) => r.split(FIELD))
    .map(([code, name, kind, count]) => ({ code, name, kind, count: +count }));
const until = async (pred, what) => {
  for (let i = 0; i < 40; i++) {
    if (pred(await listed())) return;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`lobby never showed ${what}`);
};
const pub = "p" + randomBytes(4).toString("hex");
const opener = connect(pub);
r = await opener.create("", member("Công khai", "thỏ"));
assert.equal(r.kind, K.WELCOME, text(r.data));
await until((l) => l.some((x) => x.code === pub && x.name === "Công khai" && x.kind === "thỏ" && x.count === 1), "the public room");
const visitor = connect(pub);
r = await visitor.join("", member("Khách", "mèo"));
assert.equal(r.kind, K.WELCOME, text(r.data));
await until((l) => l.some((x) => x.code === pub && x.count === 2), "two pets");
assert.ok(!(await listed()).some((x) => x.code === code), "rooms with a PIN are not listed");
visitor.ws.close();
await until((l) => l.some((x) => x.code === pub && x.count === 1), "the guest leaving");
opener.ws.close();
await until((l) => !l.some((x) => x.code === pub), "the room gone");

console.log("all room checks passed");
process.exit(0);
