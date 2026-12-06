// F03-02 contract: Organizer editor and Studio review share one design revision.
// Runs the real Core binary against a disposable PostgreSQL 17 container with
// synthetic accounts, sessions and artwork. Usage (from the repo root):
//   cargo build --locked -j 1 -p kemxtri-api --bin kemxtri-api
//   node tests/contract/f03-02-design.mjs target/debug/kemxtri-api.exe
// Environment: Docker, Node 26. Nothing outside the container is written
// except a temporary run directory that is removed at the end.
import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { createHash, randomBytes, randomUUID } from "node:crypto"
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import { crc32, deflateSync } from "node:zlib"

const coreExe = resolve(process.argv[2] ?? "target/debug/kemxtri-api.exe")
const tag = randomUUID().replaceAll("-", "").slice(0, 12)
const pgName = `kemxtri-f03-02-${tag}`
const runRoot = mkdtempSync(join(tmpdir(), `${pgName}-`))
const database = "f03_design"
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex")
const token = () => randomBytes(32).toString("base64url")

const ids = {
  organizerA: "a1000000-0000-4000-8000-000000000001",
  organizerB: "b2000000-0000-4000-8000-000000000001",
  activityA: "a1000000-0000-4000-8000-000000000004",
  activityB: "b2000000-0000-4000-8000-000000000004",
  membershipA: "a1000000-0000-4000-8000-000000000002",
  membershipB: "b2000000-0000-4000-8000-000000000002",
}
const tokens = { ownerA: token(), ownerB: token(), studio: token() }

function docker(args, input) {
  return execFileSync("docker", args, { input, encoding: "utf8" })
}

function psql(sql) {
  return docker(
    ["exec", "-i", pgName, "psql", "-v", "ON_ERROR_STOP=1", "-U", "postgres", "-d", database, "-At", "-f", "-"],
    sql
  ).trim()
}

function freePort() {
  return new Promise((done, fail) => {
    const server = createServer()
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address()
      server.close(() => done(port))
    })
    server.on("error", fail)
  })
}

// A dark synthetic PNG with the 225:20 ratio, so Exact placement applies and the
// quiet zone around the QR stands out.
function syntheticPng(width = 450, height = 40) {
  const chunk = (kind, data) => {
    const body = Buffer.concat([Buffer.from(kind), data])
    const out = Buffer.alloc(body.length + 8)
    out.writeUInt32BE(data.length, 0)
    body.copy(out, 4)
    out.writeUInt32BE(crc32(body), body.length + 4)
    return out
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(height, 4)
  header.set([8, 2, 0, 0, 0], 8)
  const row = Buffer.concat([Buffer.from([0]), Buffer.alloc(width * 3, 0)])
  for (let x = 0; x < width; x++) row.set([16, 32, 64], 1 + x * 3)
  return Buffer.concat([
    Buffer.from("\x89PNG\r\n\x1a\n", "latin1"),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(Buffer.concat(Array(height).fill(row)))),
    chunk("IEND", Buffer.alloc(0)),
  ])
}

async function main() {
  docker(["run", "--rm", "-d", "--name", pgName, "--publish", "127.0.0.1::5432", "-e", `POSTGRES_PASSWORD=${tag}`, "postgres:17"])
  for (let tries = 0; ; tries++) {
    try {
      docker(["exec", pgName, "pg_isready", "-h", "127.0.0.1", "-U", "postgres", "-q"])
      break
    } catch (error) {
      if (tries > 60) throw error
      await delay(500)
    }
  }
  const pgPort = docker(["port", pgName, "5432/tcp"]).trim().split(":").at(-1)
  const rolePassword = randomBytes(12).toString("hex")
  docker(["exec", pgName, "psql", "-v", "ON_ERROR_STOP=1", "-U", "postgres", "-c", `CREATE ROLE f03_runtime LOGIN PASSWORD '${rolePassword}'`, "-c", `CREATE DATABASE ${database} OWNER f03_runtime`])
  console.log("PostgreSQL", docker(["exec", pgName, "psql", "-U", "postgres", "-At", "-c", "SHOW server_version"]).trim())

  const port = await freePort()
  const origin = `http://127.0.0.1:${port}`
  // Browser acceptance serves the Organizer app from another origin (see HOLD below).
  const siteOrigin = process.env.F03_02_SITE_ORIGIN ?? origin
  const core = spawn(coreExe, [], {
    cwd: runRoot,
    windowsHide: true,
    env: {
      ...process.env,
      DATABASE_URL: `postgres://f03_runtime:${rolePassword}@127.0.0.1:${pgPort}/${database}`,
      HOST: "127.0.0.1",
      PORT: String(port),
      DATA_DIR: runRoot,
      FILES_DIR: join(runRoot, "files"),
      ORGANIZER_ORIGIN: siteOrigin,
      MARKETPLACE_ORIGIN: "http://localhost:3000",
      TRUST_PROXY: "false",
    },
  })
  let coreLog = ""
  core.stdout.on("data", (chunk) => (coreLog += chunk))
  core.stderr.on("data", (chunk) => (coreLog += chunk))
  try {
    for (let tries = 0; ; tries++) {
      if (core.exitCode !== null) throw new Error(`Core exited early:\n${coreLog}`)
      try {
        if ((await fetch(`${origin}/api/health`, { signal: AbortSignal.timeout(1000) })).ok) break
      } catch {
        if (tries > 120) throw new Error(`Core never became healthy:\n${coreLog}`)
      }
      await delay(500)
    }
    assert.match(coreLog, /Applied migration design_revisions v1/)
    const facts = await scenario(origin, siteOrigin)
    // The checkout hooks are Rust APIs for F03-04, so they run on this database.
    execFileSync("cargo", ["test", "--locked", "-j", "1", "-p", "kemxtri-api", "--test", "f03_02_design_store", "--", "--ignored"], {
      stdio: "inherit",
      env: {
        ...process.env,
        KEMXTRI_F03_02_DATABASE_URL: `postgres://f03_runtime:${rolePassword}@127.0.0.1:${pgPort}/${database}`,
        KEMXTRI_F03_02_DESIGN: facts.design,
        KEMXTRI_F03_02_R1: facts.r1.id,
        KEMXTRI_F03_02_R2: facts.r2.id,
        KEMXTRI_F03_02_PREVIEW1: facts.r1.previewSha256,
        KEMXTRI_F03_02_PREVIEW2: facts.r2.previewSha256,
      },
    })
    console.log("PASS Rust checkout hooks: newest approved revision r2 frozen with template paper-art/r2; other organizer and Studio refused; r1 opens by id")
    // F03_02_HOLD=<file>: keep Core and the database up for browser acceptance
    // until that file is deleted. The sessions are synthetic and die with the container.
    const hold = process.env.F03_02_HOLD
    if (hold) {
      writeFileSync(hold, JSON.stringify({ core: origin, site: siteOrigin, cookie: `kemxtri-organizer=${tokens.ownerA}`, organizerId: ids.organizerA, activityId: ids.activityA, design: facts.design, pg: pgName }))
      console.log(`HOLD ${hold}`)
      while (existsSync(hold)) await delay(500)
    }
  } finally {
    core.kill()
  }
}

async function scenario(origin, siteOrigin) {
  // Synthetic accounts, memberships and sessions. Only owner A holds the permission.
  const digest = (value) => sha(value)
  psql(`
    INSERT INTO accounts.users (id, email, name, verified, kind, role) VALUES
      ('owner-a', 'owner-a@fixture.invalid', 'Owner A', true, 'organizer', NULL),
      ('owner-b', 'owner-b@fixture.invalid', 'Owner B', true, 'organizer', NULL),
      ('studio-staff', 'studio@fixture.invalid', 'Studio', true, 'internal', 'staff');
    INSERT INTO organizers.organizers (id) VALUES ('${ids.organizerA}'), ('${ids.organizerB}');
    INSERT INTO organizers.memberships (id, organizer_id, user_id)
      SELECT seed.id::uuid, seed.organizer_id::uuid, refs.id
      FROM (VALUES ('${ids.membershipA}', '${ids.organizerA}', 'owner-a'),
                   ('${ids.membershipB}', '${ids.organizerB}', 'owner-b')) seed(id, organizer_id, account_id)
      JOIN identity.user_refs refs ON refs.legacy_user_id = seed.account_id;
    INSERT INTO activities.activities (id, organizer_id) VALUES
      ('${ids.activityA}', '${ids.organizerA}'), ('${ids.activityB}', '${ids.organizerB}');
    INSERT INTO organizers.membership_permissions (membership_id, permission) VALUES
      ('${ids.membershipA}', 'wristbands.orders.create');
    INSERT INTO accounts.sessions (token_hash, user_id, expires_at) VALUES
      ('${digest(tokens.ownerA)}', 'owner-a', now() + interval '1 hour'),
      ('${digest(tokens.ownerB)}', 'owner-b', now() + interval '1 hour'),
      ('${digest(tokens.studio)}', 'studio-staff', now() + interval '1 hour');`)

  const organizer = (who, path, init = {}) =>
    fetch(`${origin}/api/organizer/designs${path}`, {
      ...init,
      headers: { Origin: siteOrigin, ...(who ? { Cookie: `kemxtri-organizer=${tokens[who]}` } : {}), ...init.headers },
    })
  const studio = (path, init = {}) =>
    fetch(`${origin}/api/v1/studio/designs${path}`, {
      ...init,
      headers: { Authorization: `Bearer ${tokens.studio}`, ...init.headers },
    })
  const json = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) })
  const code = async (response, status, expected) => {
    assert.equal(response.status, status, `${response.url} → ${response.status}`)
    assert.deepEqual(await response.json(), { code: expected })
  }
  const seen = (revision) => ({
    designSha256: revision.designSha256,
    templateSha256: revision.templateSha256,
    assetSha256: revision.assetSha256,
    previewSha256: revision.previewSha256,
    pdfSha256: revision.pdfSha256,
  })

  // 1. Access boundaries before any data exists.
  const newDesign = { organizerId: ids.organizerA, activityId: ids.activityA, variantId: "paper-art" }
  await code(await organizer("ownerA", "", { ...json(newDesign), headers: { Origin: "https://example.invalid", "Content-Type": "application/json", Cookie: `kemxtri-organizer=${tokens.ownerA}` } }), 403, "origin")
  await code(await organizer(null, "", json(newDesign)), 401, "signedOut")
  await code(await organizer("ownerB", "", json(newDesign)), 403, "forbidden")
  await code(await organizer("ownerA", "", json({ ...newDesign, activityId: ids.activityB })), 403, "forbidden")
  await code(await organizer("ownerA", "", json({ ...newDesign, variantId: "paper-missing" })), 422, "template")
  const created = await organizer("ownerA", "", json(newDesign))
  assert.equal(created.status, 201)
  const design = (await created.json()).id
  console.log("PASS organizer A creates the item design; origin, session, other organizer, other activity and unknown variant are refused")

  // 2. Private artwork upload.
  const art = syntheticPng()
  const upload = (who, body, design_ = design) =>
    organizer(who, `/${design_}/artwork`, { method: "PUT", headers: { "Content-Type": "application/octet-stream" }, body })
  await code(await upload("ownerB", art), 403, "forbidden")
  await code(await upload("ownerA", Buffer.from("synthetic invalid file")), 422, "artwork")
  assert.equal((await upload("ownerA", Buffer.alloc(5 * 1024 * 1024 + 1))).status, 413)
  const receipt = await (await upload("ownerA", art)).json()
  assert.equal(receipt.sha256, sha(art))
  assert.equal(receipt.mediaType, "image/png")
  console.log("PASS artwork upload is scoped, inspected by the renderer and capped at 5 MiB; receipt hash matches the bytes", receipt.sha256)

  // 3. Revision 1 with a number and a QR, then the Organizer preview.
  const layout = (qr) => ({
    quantity: 31,
    artwork: { sha256: receipt.sha256, fit: "exact" },
    number: { prefix: "kx", start_from: 1, digits: 6, rect: { x_mm: 124, y_mm: 6, width_mm: 28, height_mm: 8 }, size_pt: 6, rgb: [220, 235, 250] },
    qr: { prefix: "kx", uid_digits: 10, x_mm: 185, y_mm: 4, size_mm: 12, rgb: [0, 0, 0], ...qr },
  })
  await code(await organizer("ownerB", `/${design}/revisions`, json(layout())), 403, "forbidden")
  await code(await organizer("ownerA", `/${design}/revisions`, json(layout({ size_mm: 10 }))), 422, "qrZone")
  await code(await organizer("ownerA", `/${design}/revisions`, json({ ...layout(), quantity: 1_000_000 })), 422, "capacity")
  assert.equal((await organizer("ownerA", `/${design}/revisions`, json({ ...layout(), unknown: 1 }))).status, 422)
  const r1response = await organizer("ownerA", `/${design}/revisions`, json(layout()))
  assert.equal(r1response.status, 201)
  const r1 = await r1response.json()
  assert.equal(r1.seq, 1)
  assert.equal(r1.templateRevisionId, "paper-art/r1")
  assert.equal(r1.templateCalibration, "assumed")
  assert.equal(r1.organizerApproval, null)
  const png1 = Buffer.from(await (await organizer("ownerA", `/${design}/revisions/${r1.id}/preview.png`)).arrayBuffer())
  assert.equal(sha(png1), r1.previewSha256)
  assert.deepEqual([png1.readUInt32BE(16), png1.readUInt32BE(20)], [1200, 107])
  await code(await organizer("ownerB", `/${design}/revisions/${r1.id}/preview.png`), 403, "forbidden")
  console.log("PASS revision 1 stored with template paper-art/r1 (assumed); Organizer PNG 1200×107 hashes to the stored preview; invalid layouts refused")

  // 4. Organizer approval binds to the exact proof.
  const approve = (who, revision, body) => organizer(who, `/${design}/revisions/${revision.id}/approval`, json(body))
  await code(await approve("ownerA", r1, { ...seen(r1), previewSha256: "0".repeat(64) }), 409, "stale")
  await code(await approve("ownerB", r1, seen(r1)), 403, "forbidden")
  const approved = await (await approve("ownerA", r1, seen(r1))).json()
  assert.equal(approved.organizerApproval.actorId, "owner-a")
  const again = await (await approve("ownerA", r1, seen(r1))).json()
  assert.deepEqual(again.organizerApproval, approved.organizerApproval)
  console.log("PASS approval needs the exact preview hash, the organizer's permission, and repeats return the first decision")

  // 5. Studio opens the revision only after both decisions.
  await code(await studio(`/${design}/revisions/${r1.id}/sample.pdf`), 409, "reviewRequired")
  await code(await organizer("ownerA", `/${design}/revisions`, { headers: { Cookie: `kemxtri-organizer=${tokens.studio}` } }), 403, "forbidden")
  assert.equal((await fetch(`${origin}/api/v1/studio/designs/${design}/revisions`, { headers: { Authorization: `Bearer ${tokens.ownerA}` } })).status, 403)
  const review = await studio(`/${design}/revisions/${r1.id}/review-sample.pdf`)
  const pdf1 = Buffer.from(await review.arrayBuffer())
  assert.equal(review.headers.get("content-type"), "application/pdf")
  assert.equal(pdf1.subarray(0, 4).toString(), "%PDF")
  assert.equal(sha(pdf1), r1.pdfSha256)
  const reviewPost = (revision, body) => studio(`/${design}/revisions/${revision.id}/review`, json(body))
  await code(await reviewPost(r1, { ...seen(r1), pdfSha256: "0".repeat(64) }), 409, "stale")
  const reviewed = await (await reviewPost(r1, seen(r1))).json()
  assert.equal(reviewed.studioReview.actorId, "studio-staff")
  const open1 = Buffer.from(await (await studio(`/${design}/revisions/${r1.id}/sample.pdf`)).arrayBuffer())
  assert.equal(sha(open1), r1.pdfSha256)
  console.log("PASS Studio PDF is refused until Organizer approval and Studio review are both on file; then it hashes to the Organizer-approved PDF")

  // 6. The catalog changes after approval. The stored revision does not.
  psql(`
    INSERT INTO catalog.print_template_revisions
      (variant_id, revision, print_area_width_mm, print_area_height_mm, slot_width_mm, slot_height_mm,
       slots_per_sheet, bleed_mm, trim_tolerance_mm, font_min_pt, qr_min_module_mm, upload_formats, upload_max_bytes)
      SELECT variant_id, 2, print_area_width_mm, print_area_height_mm, slot_width_mm, slot_height_mm,
             slots_per_sheet, bleed_mm, trim_tolerance_mm, font_min_pt, 0.6, upload_formats, upload_max_bytes
      FROM catalog.print_template_revisions WHERE variant_id = 'paper-art' AND revision = 1;
    UPDATE catalog.product_variants SET current_template_revision = 2 WHERE id = 'paper-art';`)
  const open1b = Buffer.from(await (await studio(`/${design}/revisions/${r1.id}/sample.pdf`)).arrayBuffer())
  assert.equal(sha(open1b), r1.pdfSha256)
  const list = await (await organizer("ownerA", "/" + design + "/revisions")).json()
  assert.equal(list[0].templateRevisionId, "paper-art/r1")
  await code(await organizer("ownerA", `/${design}/revisions`, json(layout())), 422, "qrZone")
  console.log("PASS after catalog template r2 (QR module ≥ 0.6 mm) the approved r1 still opens byte for byte; the same layout no longer passes the new template")

  // 7. Studio shifts the QR: a new revision needs its own preview and decisions.
  const shifted = layout({ x_mm: 186, y_mm: 3.6, size_mm: 12.7 })
  const r2response = await studio(`/${design}/revisions`, json(shifted))
  assert.equal(r2response.status, 201)
  const r2 = await r2response.json()
  assert.equal(r2.seq, 2)
  assert.equal(r2.templateRevisionId, "paper-art/r2")
  assert.notEqual(r2.previewSha256, r1.previewSha256)
  assert.equal(r2.organizerApproval, null)
  assert.equal(r2.studioReview, null)
  await code(await studio(`/${design}/revisions/${r2.id}/sample.pdf`), 409, "approvalRequired")
  await code(await approve("ownerA", r2, seen(r1)), 409, "stale")
  const ready = await (await studio(`/${design}/ready`)).json()
  assert.equal(ready.id, r1.id)
  await approve("ownerA", r2, seen(r2))
  await code(await studio(`/${design}/revisions/${r2.id}/sample.pdf`), 409, "reviewRequired")
  await reviewPost(r2, seen(r2))
  const open2 = Buffer.from(await (await studio(`/${design}/revisions/${r2.id}/sample.pdf`)).arrayBuffer())
  assert.equal(sha(open2), r2.pdfSha256)
  assert.notEqual(sha(open2), sha(open1))
  const ready2 = await (await studio(`/${design}/ready`)).json()
  assert.equal(ready2.id, r2.id)
  assert.equal(sha(Buffer.from(await (await studio(`/${design}/revisions/${r1.id}/sample.pdf`)).arrayBuffer())), r1.pdfSha256)
  console.log("PASS shifted QR is revision 2 with new hashes and no decisions; Studio opens it only after a new approval and review; r1 stays openable")

  // 8. Stored records cannot be rewritten, and the stored bytes hash to the recorded values.
  for (const statement of [
    "UPDATE wristbands.design_revisions SET created_by = 'x'",
    "DELETE FROM wristbands.design_decisions",
    "UPDATE wristbands.design_objects SET created_at_ms = 1",
    "DELETE FROM wristbands.designs",
  ]) {
    assert.throws(() => psql(statement), /append-only|violates/, statement)
  }
  assert.equal(psql("SELECT count(*) FROM wristbands.design_revisions r JOIN wristbands.design_objects o ON o.design_id = r.design_id AND o.sha256 IN (r.preview_sha256, r.pdf_sha256) WHERE o.sha256 = sha256(o.bytes)"), "4")
  assert.equal(psql("SELECT count(*) FROM audit.audit_logs WHERE action LIKE 'wristbands.designs.%'"), "4")
  console.log("PASS design records are append-only; every stored object hashes to its recorded value; four decisions are in the audit log")
  return { design, r1, r2 }
}

try {
  await main()
} finally {
  try {
    docker(["stop", pgName])
  } catch {
    // The container may never have started.
  }
  rmSync(runRoot, { recursive: true, force: true })
}
