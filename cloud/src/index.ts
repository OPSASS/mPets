import { DurableObject } from "cloudflare:workers";

export interface Env {
  ROOMS: DurableObjectNamespace<Room>;
  LOBBY: DurableObjectNamespace<Lobby>;
}

/** Frame kinds, the same numbers as `kind` in the app's `lan.rs`. */
const K = {
  CHALLENGE: 1,
  HELLO: 2,
  WELCOME: 3,
  REJECT: 4,
  MEMBERS: 5,
  STATUS: 6,
  PING: 12,
  /** Opens the room: `pin FIELD member`. Cloud rooms only. */
  CREATE: 25,
  /** The room's creator sends member `to` away. Cloud rooms only. */
  KICK: 26,
} as const;

/** Kinds members may send each other; anything else is dropped. */
const RELAY = new Set([6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24]);

const MAGIC = "MPETS1";
const HOST_ID = 1;
const MAX_PETS = 10;
const MAX_NAME = 24;
const MAX_STATUS = 80;
/** Largest frame before joining, and after (a visiting pet carries its pictures). */
const MAX_HELLO = 2048;
const MAX_FRAME = 12 << 20;
/** Wrong PINs from one address before it is shut out, and for how long. */
const MAX_FAILS = 5;
const LOCKOUT_MS = 60_000;
/** Connections still proving their PIN, at most. */
const MAX_PENDING = 20;
/** Messages a member may send: a burst, then this many a second. */
const BURST = 200;
const PER_SEC = 100;
const FIELD = "\u001f";
const RECORD = "\u001e";
/** A public room tells the lobby it is still open this often; the lobby forgets it after `LISTED_FOR`. */
const LIST_EVERY_MS = 60_000;
const LISTED_FOR_MS = 150_000;
/** Public rooms the lobby lists at most. */
const MAX_LISTED = 100;

/** What a connection carries across hibernation. `id` 0 = still proving its PIN. */
interface Seat {
  id: number;
  name: string;
  kind: string;
  status: string;
  nonce: string;
  ip: string;
}

interface Member {
  id: number;
  name: string;
  kind: string;
  status: string;
}

/** Text from a member: no control characters, at most `max` characters, trimmed. */
function clean(s: string, max: number): string {
  return Array.from(s.replace(/\p{Cc}/gu, "")).slice(0, max).join("").trim();
}

function frame(kind: number, from: number, to: number, data: Uint8Array | string = new Uint8Array()): Uint8Array {
  const body = typeof data === "string" ? new TextEncoder().encode(data) : data;
  const out = new Uint8Array(3 + body.length);
  out.set([kind, from, to]);
  out.set(body, 3);
  return out;
}

const text = (d: Uint8Array) => new TextDecoder().decode(d);
const hex = (d: Uint8Array) => Array.from(d, (b) => b.toString(16).padStart(2, "0")).join("");
const unhex = (s: string) => new Uint8Array((s.match(/../g) ?? []).map((h) => parseInt(h, 16)));

/** Proof of the PIN for one challenge: sha256(nonce, MAGIC, pin), as the app computes it. */
async function proof(nonce: Uint8Array, pin: string): Promise<Uint8Array> {
  const tail = new TextEncoder().encode(MAGIC + pin.trim());
  const d = new Uint8Array(nonce.length + tail.length);
  d.set(nonce);
  d.set(tail, nonce.length);
  return new Uint8Array(await crypto.subtle.digest("SHA-256", d));
}

/** Compares every byte, so the time taken does not hint at the PIN. */
function same(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  let x = 0;
  for (let i = 0; i < a.length; i++) x |= a[i] ^ b[i];
  return x === 0;
}

/** A member as the app encodes it: `id FIELD name FIELD kind FIELD status`. */
function decodeMember(s: string): Member {
  const [, name = "", kind = "", status = ""] = s.split(FIELD);
  const n = clean(name, MAX_NAME);
  return { id: 0, name: n || "Pet", kind: clean(kind, MAX_NAME), status: clean(status, MAX_STATUS) };
}

function encodeMembers(list: Member[]): string {
  return list.map((m) => [m.id, m.name, m.kind, m.status].join(FIELD)).join(RECORD);
}

/** One room: checks PINs, numbers the pets and passes their messages on, like the host's hub in a LAN room. */
export class Room extends DurableObject<Env> {
  /** Message allowance per connection; lost on hibernation, which only refills it. */
  private budget = new Map<WebSocket, { left: number; at: number }>();

  async fetch(req: Request): Promise<Response> {
    const code = req.headers.get("X-Room-Code");
    if (code && (await this.ctx.storage.get<string>("code")) !== code) {
      await this.ctx.storage.put("code", code);
    }
    if (req.headers.get("Upgrade") !== "websocket") {
      return new Response("Expected a WebSocket", { status: 426 });
    }
    const pending = this.ctx.getWebSockets().filter((w) => this.seat(w)?.id === 0).length;
    if (pending >= MAX_PENDING) {
      return new Response("Busy", { status: 503 });
    }
    const [client, server] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(server);
    const nonce = crypto.getRandomValues(new Uint8Array(16));
    const seat: Seat = { id: 0, name: "", kind: "", status: "", nonce: hex(nonce), ip: req.headers.get("CF-Connecting-IP") ?? "" };
    server.serializeAttachment(seat);
    server.send(frame(K.CHALLENGE, HOST_ID, 0, nonce));
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws: WebSocket, msg: ArrayBuffer | string): Promise<void> {
    if (typeof msg === "string") return;
    const d = new Uint8Array(msg);
    const seat = this.seat(ws);
    if (!seat || d.length < 3) return;
    if (seat.id === 0) {
      await this.hello(ws, seat, d);
      return;
    }
    if (d.length > MAX_FRAME || !this.spend(ws)) return;
    const [kind, , to] = d;
    if (kind === K.PING) {
      // Answered so the app's silence check sees the room is still there.
      ws.send(frame(K.PING, HOST_ID, seat.id));
      return;
    }
    if (kind === K.KICK) {
      if (seat.id === HOST_ID && to !== HOST_ID) {
        const w = this.socketOf(to);
        if (w) this.sendAway(w, "Chủ phòng đã mời bạn ra khỏi phòng.");
        this.shareMembers(w);
      }
      return;
    }
    if (!RELAY.has(kind)) return;
    if (kind === K.STATUS) {
      seat.status = clean(text(d.subarray(3)), MAX_STATUS);
      ws.serializeAttachment(seat);
      this.shareMembers();
      return;
    }
    if (to !== 0 && !this.socketOf(to)) return;
    const out = d.slice();
    out[1] = seat.id;
    for (const [w, s] of this.seated()) {
      if (to === 0 ? s.id !== seat.id : s.id === to) this.send(w, out);
    }
  }

  async webSocketClose(ws: WebSocket, code: number, reason: string): Promise<void> {
    this.left(ws);
    try {
      ws.close(code, reason);
    } catch {
      // Already closed.
    }
  }

  async webSocketError(ws: WebSocket): Promise<void> {
    this.left(ws);
  }

  /** Keeps a public room in the lobby's list while its creator is in it. */
  async alarm(): Promise<void> {
    if (this.socketOf(HOST_ID) && (await this.ctx.storage.get<string>("pin")) === "") {
      await this.list();
      await this.ctx.storage.setAlarm(Date.now() + LIST_EVERY_MS);
    } else {
      await this.unlist();
    }
  }

  /** Puts a public room (no PIN) in the lobby's list, with its name and head count. */
  private async list(): Promise<void> {
    const code = await this.ctx.storage.get<string>("code");
    const host = this.seated().find(([, s]) => s.id === HOST_ID)?.[1];
    if (code && host) await this.lobby().put(code, host.name, host.kind, this.seated().length);
  }

  private async unlist(): Promise<void> {
    const code = await this.ctx.storage.get<string>("code");
    if (code) await this.lobby().remove(code);
  }

  private lobby(): DurableObjectStub<Lobby> {
    return this.env.LOBBY.get(this.env.LOBBY.idFromName("lobby"));
  }

  /** The first message: a guest proving the PIN (HELLO), or the creator opening the room (CREATE). */
  private async hello(ws: WebSocket, seat: Seat, d: Uint8Array): Promise<void> {
    if (d.length > MAX_HELLO) return this.sendAway(ws, "Lời chào không hợp lệ.");
    const [kind] = d;
    const body = d.subarray(3);
    const pin = await this.ctx.storage.get<string>("pin");
    const host = this.socketOf(HOST_ID);
    let id: number;
    let member: Member;
    if (kind === K.CREATE) {
      const [p = "", ...rest] = text(body).split(FIELD);
      const newPin = p.trim();
      // No PIN: a public room, listed in the lobby for anyone to join.
      if (newPin !== "" && (newPin.length < 4 || newPin.length > 32)) return this.sendAway(ws, "Mã PIN phải dài từ 4 đến 32 ký tự.");
      if (host) return this.sendAway(ws, "Mã phòng này đang có người dùng, hãy chọn mã khác.");
      await this.ctx.storage.put("pin", newPin);
      if (newPin === "") await this.ctx.storage.setAlarm(Date.now() + 1_000);
      id = HOST_ID;
      member = decodeMember(rest.join(FIELD));
    } else if (kind === K.HELLO && body.length >= 32) {
      if (pin === undefined || !host) return this.sendAway(ws, "Phòng không tồn tại hoặc đã đóng.");
      const key = `fail:${seat.ip}`;
      const fail = await this.ctx.storage.get<{ n: number; at: number }>(key);
      const now = Date.now();
      if (fail && fail.n >= MAX_FAILS && now - fail.at < LOCKOUT_MS) {
        return this.sendAway(ws, "Nhập sai PIN quá nhiều lần. Thử lại sau 1 phút.");
      }
      if (!same(body.subarray(0, 32), await proof(unhex(seat.nonce), pin))) {
        const n = fail && now - fail.at < LOCKOUT_MS ? fail.n + 1 : 1;
        await this.ctx.storage.put(key, { n, at: now });
        return this.sendAway(ws, "Sai mã PIN.");
      }
      await this.ctx.storage.delete(key);
      const taken = new Set(this.seated().map(([, s]) => s.id));
      const free = [...Array(MAX_PETS - 1).keys()].map((i) => i + 2).find((i) => !taken.has(i));
      if (free === undefined) return this.sendAway(ws, `Phòng đã đủ ${MAX_PETS} pet.`);
      id = free;
      member = decodeMember(text(body.subarray(32)));
    } else {
      return this.sendAway(ws, "Lời chào không hợp lệ.");
    }
    Object.assign(seat, { id, name: member.name, kind: member.kind, status: member.status, nonce: "" });
    ws.serializeAttachment(seat);
    this.send(ws, frame(K.WELCOME, HOST_ID, id, encodeMembers(this.members())));
    this.shareMembers();
    if (pin === "" || (kind === K.CREATE && (await this.ctx.storage.get<string>("pin")) === "")) await this.list();
  }

  /** A member left: the others get the new list, or everyone goes when the creator leaves. */
  private left(ws: WebSocket): void {
    const seat = this.seat(ws);
    this.budget.delete(ws);
    if (!seat || seat.id <= 0) return;
    if (seat.id === HOST_ID) {
      for (const [w] of this.seated(ws)) this.sendAway(w, "Chủ phòng đã đóng phòng.");
      this.ctx.waitUntil(this.unlist().then(() => this.ctx.storage.delete("pin")).then(() => this.ctx.storage.deleteAlarm()));
      return;
    }
    this.shareMembers(ws);
    this.ctx.waitUntil(
      this.ctx.storage.get<string>("pin").then((pin) => (pin === "" ? this.list() : undefined)),
    );
  }

  /** Sends the member list to everyone in the room (but `gone`, which is leaving). */
  private shareMembers(gone?: WebSocket | null): void {
    const f = frame(K.MEMBERS, HOST_ID, 0, encodeMembers(this.members(gone)));
    for (const [w] of this.seated(gone)) this.send(w, f);
  }

  /** Members in the room, by id. */
  private members(gone?: WebSocket | null): Member[] {
    return this.seated(gone).map(([, s]) => ({ id: s.id, name: s.name, kind: s.kind, status: s.status }));
  }

  /** Open connections that are in the room, by id, without `gone`. */
  private seated(gone?: WebSocket | null): [WebSocket, Seat][] {
    const out: [WebSocket, Seat][] = [];
    for (const w of this.ctx.getWebSockets()) {
      const s = this.seat(w);
      if (w !== gone && s && s.id > 0 && w.readyState === WebSocket.OPEN) out.push([w, s]);
    }
    return out.sort((a, b) => a[1].id - b[1].id);
  }

  private socketOf(id: number): WebSocket | undefined {
    return this.seated().find(([, s]) => s.id === id)?.[0];
  }

  private seat(ws: WebSocket): Seat | null {
    return ws.deserializeAttachment() as Seat | null;
  }

  /** Takes one message from the connection's allowance; false when it is used up. */
  private spend(ws: WebSocket): boolean {
    const now = Date.now();
    const b = this.budget.get(ws) ?? { left: BURST, at: now };
    b.left = Math.min(BURST, b.left + ((now - b.at) / 1000) * PER_SEC);
    b.at = now;
    const ok = b.left >= 1;
    if (ok) b.left -= 1;
    this.budget.set(ws, b);
    return ok;
  }

  private send(ws: WebSocket, f: Uint8Array): void {
    try {
      ws.send(f);
    } catch {
      // Closing: its close handler tidies up.
    }
  }

  /** Tells a connection why, then closes it. */
  private sendAway(ws: WebSocket, why: string): void {
    this.send(ws, frame(K.REJECT, HOST_ID, 0, why));
    const seat = this.seat(ws);
    if (seat) {
      seat.id = -1;
      ws.serializeAttachment(seat);
    }
    try {
      ws.close(1000, "bye");
    } catch {
      // Already closed.
    }
  }
}

/** The list of public rooms: `code FIELD name FIELD kind FIELD count` records, newest first. */
/** Downloads counted from the web page, one per button. */
const DOWNLOADS = ["win", "arm", "intel", "drive"] as const;
type Download = (typeof DOWNLOADS)[number];

export class Lobby extends DurableObject<Env> {
  /** Counts a download of `kind` unless `who` (a hashed address) already counted one today. */
  async hit(kind: Download, who: string): Promise<void> {
    const day = new Date().toISOString().slice(0, 10);
    if ((await this.ctx.storage.get<string>("seen-day")) !== day) {
      const old = await this.ctx.storage.list({ prefix: "s:" });
      for (let keys = [...old.keys()]; keys.length; keys = keys.slice(128)) await this.ctx.storage.delete(keys.slice(0, 128));
      await this.ctx.storage.put("seen-day", day);
    }
    const seen = `s:${who}:${kind}`;
    if (await this.ctx.storage.get(seen)) return;
    await this.ctx.storage.put(seen, 1);
    await this.ctx.storage.put(`d:${kind}`, ((await this.ctx.storage.get<number>(`d:${kind}`)) ?? 0) + 1);
  }

  async downloads(): Promise<Record<Download | "total", number>> {
    const got = await this.ctx.storage.get<number>(DOWNLOADS.map((k) => `d:${k}`));
    const out = Object.fromEntries(DOWNLOADS.map((k) => [k, got.get(`d:${k}`) ?? 0])) as Record<Download | "total", number>;
    out.total = DOWNLOADS.reduce((n, k) => n + out[k], 0);
    return out;
  }

  async put(code: string, name: string, kind: string, count: number): Promise<void> {
    await this.ctx.storage.put(`r:${code}`, { name: clean(name, MAX_NAME), kind: clean(kind, MAX_NAME), count, at: Date.now() });
  }

  async remove(code: string): Promise<void> {
    await this.ctx.storage.delete(`r:${code}`);
  }

  async list(): Promise<string> {
    const now = Date.now();
    const rooms = await this.ctx.storage.list<{ name: string; kind: string; count: number; at: number }>({ prefix: "r:" });
    const live = [...rooms].filter(([, r]) => now - r.at < LISTED_FOR_MS);
    const stale = [...rooms.keys()].filter((k) => now - rooms.get(k)!.at >= LISTED_FOR_MS);
    if (stale.length) await this.ctx.storage.delete(stale);
    return live
      .sort((a, b) => b[1].at - a[1].at)
      .slice(0, MAX_LISTED)
      .map(([k, r]) => [k.slice(2), r.name, r.kind, r.count].join(FIELD))
      .join(RECORD);
  }
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    const url = new URL(req.url);
    if (url.pathname === "/") {
      return new Response("MPets rooms");
    }
    if (url.pathname === "/rooms") {
      const list = await env.LOBBY.get(env.LOBBY.idFromName("lobby")).list();
      return new Response(list, { headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" } });
    }
    if (url.pathname === "/downloads") {
      const lobby = env.LOBBY.get(env.LOBBY.idFromName("lobby"));
      if (req.method === "POST") {
        const kind = (await req.text()).trim() as Download;
        if (!DOWNLOADS.includes(kind)) return new Response("Bad kind", { status: 400 });
        // Only a hash of the address is kept, and only until the day ends.
        const ip = req.headers.get("CF-Connecting-IP") ?? "";
        const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode("mpets-dl:" + ip));
        const who = [...new Uint8Array(hash).slice(0, 12)].map((b) => b.toString(16).padStart(2, "0")).join("");
        await lobby.hit(kind, who);
        return new Response(null, { status: 204 });
      }
      return Response.json(await lobby.downloads(), { headers: { "Cache-Control": "no-store" } });
    }
    const m = url.pathname.match(/^\/room\/([A-Za-z0-9-]{3,32})$/);
    if (m) {
      const code = m[1].toLowerCase();
      const fwd = new Request(req);
      fwd.headers.set("X-Room-Code", code);
      return env.ROOMS.get(env.ROOMS.idFromName(code)).fetch(fwd);
    }
    return new Response("Not found", { status: 404 });
  },
} satisfies ExportedHandler<Env>;
