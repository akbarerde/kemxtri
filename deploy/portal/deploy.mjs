import { execFileSync, spawn } from "node:child_process"
import { readFileSync } from "node:fs"
import { pipeline } from "node:stream/promises"
import { setTimeout as delay } from "node:timers/promises"
import { fileURLToPath } from "node:url"
import { parseEnv } from "node:util"

const root = fileURLToPath(new URL("../../", import.meta.url))

function git(...args) {
  return execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim()
}

function completed(process, name) {
  return new Promise((resolve, reject) => {
    process.once("error", reject)
    process.once("close", (code) => {
      if (code === 0) resolve()
      else reject(new Error(`${name} exited with ${code ?? "a signal"}`))
    })
  })
}

const remote = `
set -eu
root=/opt/kemxtri
cd "$root"
exec 9>deploy.lock
flock -n 9
rm -rf -- src.new
mkdir src.new
tar -xf - -C src.new
rm -rf -- src.old
if [ -d src ]; then mv src src.old; fi
mv src.new src
cd src
PORTAL_ENV_FILE="$root/.env" docker compose --env-file "$root/.env" -f deploy/portal/compose.yaml up -d --build --force-recreate
`

async function deploy() {
  if (git("status", "--porcelain", "--untracked-files=normal")) {
    throw new Error(
      "Commit or remove the working tree changes before deploying."
    )
  }
  const config = parseEnv(
    readFileSync(new URL(".env.deploy", import.meta.url), "utf8")
  )
  const { DEPLOY_HOST: host, PORTAL_DOMAIN: domain } = config
  const hostname = /^[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?$/
  if (!host || !hostname.test(host) || !domain || !hostname.test(domain)) {
    throw new Error(
      "Set DEPLOY_HOST and PORTAL_DOMAIN in deploy/portal/.env.deploy."
    )
  }

  const head = git("rev-parse", "HEAD")
  const archive = spawn("git", ["archive", head], {
    cwd: root,
    stdio: ["ignore", "pipe", "inherit"],
  })
  const server = spawn(
    "ssh",
    ["-o", "BatchMode=yes", `kemxtri@${host}`, remote],
    { stdio: ["pipe", "inherit", "inherit"] }
  )
  try {
    await Promise.all([
      completed(archive, "git archive"),
      completed(server, "ssh"),
      pipeline(archive.stdout, server.stdin),
    ])
  } catch (error) {
    archive.kill()
    server.kill()
    throw error
  }

  const health = `https://${domain}/api/health`
  const deadline = Date.now() + 120_000
  while (Date.now() < deadline) {
    try {
      const response = await fetch(health, {
        redirect: "error",
        signal: AbortSignal.timeout(
          Math.min(5000, Math.max(1, deadline - Date.now()))
        ),
      })
      if (response.ok && (await response.json()).ok === true) {
        console.log(`Deployed ${head} to https://${domain}`)
        return
      }
    } catch {
      // Wait for Caddy and the web container to start serving.
    }
    await delay(Math.min(2000, Math.max(0, deadline - Date.now())))
  }
  throw new Error(`No healthy response from ${health} after 120 seconds.`)
}

try {
  await deploy()
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
