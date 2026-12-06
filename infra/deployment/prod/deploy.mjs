import { execFileSync, spawn } from "node:child_process"
import { readFileSync } from "node:fs"
import { pipeline } from "node:stream/promises"
import { fileURLToPath } from "node:url"
import { parseEnv } from "node:util"

const root = fileURLToPath(new URL("../../../", import.meta.url))
const domainKeys = [
  "MARKETPLACE_DOMAIN",
  "ORGANIZER_DOMAIN",
  "AUTH_DOMAIN",
  "TEAM_DOMAIN",
]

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

async function deploy() {
  const args = process.argv.slice(2)
  const rollback = args.length === 1 && args[0] === "--rollback"
  const prepare = args.length === 1 && args[0] === "--prepare-fallback"
  const cutover = args.length === 1 && args[0] === "--prepare-studio-cutover"
  if (args.length && !rollback && !prepare && !cutover) {
    throw new Error("Usage: pnpm prod:deploy [--prepare-fallback | --prepare-studio-cutover | --rollback]")
  }
  if (git("status", "--porcelain", "--untracked-files=normal")) {
    throw new Error(
      "Commit or remove the working tree changes before deploying."
    )
  }
  const config = parseEnv(
    readFileSync(new URL(".env.deploy", import.meta.url), "utf8")
  )
  const host = config.DEPLOY_HOST
  const domains = domainKeys.map((key) => config[key]?.toLowerCase())
  const hostname =
    /^(?=.{1,253}$)[a-z\d](?:[a-z\d-]{0,61}[a-z\d])?(?:\.[a-z\d](?:[a-z\d-]{0,61}[a-z\d])?)*$/i
  if (![host, ...domains].every((value) => value && hostname.test(value))) {
    throw new Error(
      `Set DEPLOY_HOST and ${domainKeys.join(", ")} in infra/deployment/prod/.env.deploy.`
    )
  }
  if (new Set(domains).size !== domains.length) {
    throw new Error("Set four distinct web domains in infra/deployment/prod/.env.deploy.")
  }

  const release = readFileSync(new URL("release.sh", import.meta.url), "utf8")
    .replaceAll("\r\n", "\n")
  const head = git("rev-parse", "HEAD")
  const mode = prepare ? "prepare-fallback" : cutover ? "prepare-studio-cutover" : "deploy"
  const operation = rollback ? ["rollback"] : [mode, head]
  const quote = (value) => "'" + value.replaceAll("'", "'\\''") + "'"
  const remote = ["bash", "-c", quote(release), "--", ...operation, ...domains].join(" ")
  const server = spawn(
    "ssh",
    ["-o", "BatchMode=yes", `kemxtri@${host}`, remote],
    { stdio: [rollback ? "ignore" : "pipe", "inherit", "inherit"] }
  )
  const remoteDone = completed(server, "ssh")
  if (rollback) return remoteDone

  const archive = spawn("git", ["archive", head], {
    cwd: root,
    stdio: ["ignore", "pipe", "inherit"],
  })
  try {
    await Promise.all([
      completed(archive, "git archive"),
      remoteDone,
      pipeline(archive.stdout, server.stdin),
    ])
  } catch (error) {
    archive.kill()
    server.kill()
    throw error
  }

}

try {
  await deploy()
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
