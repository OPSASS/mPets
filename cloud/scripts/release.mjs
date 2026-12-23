import { createHash, generateKeyPairSync, createPrivateKey, createPublicKey, sign } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { execSync } from "node:child_process";

const cloud = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const root = resolve(cloud, "..");
const KEY = process.env.MPETS_SIGN_KEY ?? join(homedir(), ".mpets", "update-key.pem");
const OUT = join(cloud, "public", "update");
/** Largest file Workers static assets serve. */
const MAX_ASSET = 25 * 1024 * 1024;

/** The bytes the app checks the signature over; must match `signed_text` in src/update.rs. */
const signedText = (m) => `MPETS-UPDATE\n${m.version}\n${m.file}\n${m.sha256}\n${m.size}`;

/** The P-256 public key as the app embeds it: X then Y, 64 bytes in hex. */
function publicHex(key) {
  const jwk = createPublicKey(key).export({ format: "jwk" });
  return Buffer.concat([Buffer.from(jwk.x, "base64url"), Buffer.from(jwk.y, "base64url")]).toString("hex");
}

if (process.argv[2] === "keygen") {
  if (existsSync(KEY)) {
    console.error(`${KEY} already exists; not replacing it.`);
  } else {
    mkdirSync(dirname(KEY), { recursive: true });
    const { privateKey } = generateKeyPairSync("ec", { namedCurve: "P-256" });
    writeFileSync(KEY, privateKey.export({ format: "pem", type: "pkcs8" }), { mode: 0o600 });
    console.log(`Private key written to ${KEY}. Back it up; anyone holding it can publish updates.`);
  }
  console.log(`PUBLIC_KEY = "${publicHex(createPrivateKey(readFileSync(KEY)))}"`);
  process.exit(0);
}

const key = createPrivateKey(readFileSync(KEY));
const version = readFileSync(join(root, "Cargo.toml"), "utf8").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
if (!version) throw new Error("no version in Cargo.toml");
const exe = join(root, "target", "release", "mpets.exe");
const bytes = readFileSync(exe);
if (bytes.length > MAX_ASSET) throw new Error(`mpets.exe is ${bytes.length} bytes, over the ${MAX_ASSET} byte asset limit`);
const built = readFileSync(exe, "latin1");
if (!built.includes(publicHex(key))) {
  // The public key sits in the exe as hex text; a build without it could not check this signature.
  throw new Error("this mpets.exe does not carry the public key of the signing key: rebuild after updating src/update.rs");
}

const notes = process.argv.slice(2).join(" ");

/** The signed manifest of one platform's download. */
function signed(path, file) {
  const data = readFileSync(path);
  const m = {
    version,
    file,
    sha256: createHash("sha256").update(data).digest("hex"),
    size: String(data.length),
    notes,
    date: new Date(statSync(path).mtime).toISOString(),
  };
  m.sig = sign("sha256", Buffer.from(signedText(m)), { key, dsaEncoding: "ieee-p1363" }).toString("hex");
  return m;
}

const file = `mpets-${version}.exe`;
const manifest = signed(exe, file);

// The macOS apps, one per chip, are built on a Mac or by the release workflow: put their zips in
// dist/ to ship them too.
const dist = join(root, "dist");
const macArchs = ["arm64", "x64"];
const macZip = (arch) => join(dist, `MPets-v${version}-macos-${arch}.zip`);
if (macArchs.some((a) => !existsSync(macZip(a)))) {
  // The release workflow attaches them to the GitHub release of the same tag.
  try {
    execSync(`gh release download v${version} --pattern "*-macos-*.zip" --dir "${dist}" --clobber`, { cwd: root, stdio: "ignore" });
  } catch {}
}
const macs = macArchs.filter((a) => existsSync(macZip(a)));
for (const a of macs) {
  if (statSync(macZip(a)).size > MAX_ASSET) throw new Error(`${macZip(a)} is over the ${MAX_ASSET} byte asset limit`);
}

mkdirSync(OUT, { recursive: true });
for (const f of readdirSync(OUT)) rmSync(join(OUT, f));
copyFileSync(exe, join(OUT, file));
writeFileSync(join(OUT, "latest.json"), JSON.stringify(manifest, null, 2));
for (const a of macArchs) {
  if (!macs.includes(a)) {
    console.log(`No ${macZip(a)}: Macs with this chip keep their version until it is shipped.`);
    continue;
  }
  const macFile = `mpets-${version}-macos-${a}.zip`;
  copyFileSync(macZip(a), join(OUT, macFile));
  writeFileSync(join(OUT, `latest-macos-${a}.json`), JSON.stringify(signed(macZip(a), macFile), null, 2));
}
console.log(`Signed v${version} (${manifest.sha256.slice(0, 12)}...)${macs.length ? ` with the macOS apps for ${macs.join(", ")}` : ""}, deploying.`);
execSync("npm run deploy", { cwd: cloud, stdio: "inherit" });
