// Local lab only: registers the KEMXTRI clients, the mail sink and the
// read-only adapter user on a fresh instance.
//   node infra/deployment/idp/lab/provision.mjs <idp-url> <operator-token-file> <output-dir> <main> <organizer> <team>
import { readFile, writeFile } from "node:fs/promises"
import { join } from "node:path"

const [idp, tokenFile, output, ...origins] = process.argv.slice(2)
if (!idp || !tokenFile || !output || origins.length !== 3) {
  throw new Error(
    "Usage: provision.mjs <idp> <token> <out> <main> <org> <team>"
  )
}
for (const value of [idp, ...origins]) {
  if (!["localhost", "127.0.0.1"].includes(new URL(value).hostname)) {
    throw new Error("The lab provisioning only accepts loopback addresses")
  }
}
const [, organizer] = origins
const token = (await readFile(tokenFile, "utf8")).trim()

async function post(path, body) {
  const response = await fetch(`${idp}${path}`, {
    method: "POST",
    headers: {
      authorization: `Bearer ${token}`,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(30_000),
  })
  const text = await response.text()
  if (!response.ok) throw new Error(`${path} ${response.status}: ${text}`)
  return JSON.parse(text)
}

const project = await post("/management/v1/projects", { name: "KEMXTRI lab" })

const application = (name, appType, authMethodType, hosts) =>
  post(`/management/v1/projects/${project.id}/apps/oidc`, {
    name,
    appType,
    authMethodType,
    responseTypes: ["OIDC_RESPONSE_TYPE_CODE"],
    grantTypes: ["OIDC_GRANT_TYPE_AUTHORIZATION_CODE"],
    redirectUris: hosts.map((host) => `${host}/api/auth/oidc/callback`),
    postLogoutRedirectUris: hosts.map((host) => `${host}/`),
    // Loopback HTTP redirects are only accepted in development mode.
    devMode: true,
  })

const web = await application(
  "Web",
  "OIDC_APP_TYPE_WEB",
  "OIDC_AUTH_METHOD_TYPE_BASIC",
  origins
)
const [consoleApp, studio] = [
  await application(
    "Console",
    "OIDC_APP_TYPE_USER_AGENT",
    "OIDC_AUTH_METHOD_TYPE_NONE",
    [organizer]
  ),
  await application(
    "Studio",
    "OIDC_APP_TYPE_USER_AGENT",
    "OIDC_AUTH_METHOD_TYPE_NONE",
    [organizer]
  ),
]

const mail = await post("/admin/v1/email/smtp", {
  senderAddress: "no-reply@localhost",
  senderName: "KEMXTRI lab",
  host: "smtp-sink:2525",
  tls: false,
  none: {},
})
await post(`/admin/v1/email/${mail.id}/_activate`, {})

const viewer = await post("/management/v1/users/machine", {
  userName: "kemxtri-revocation",
  name: "Revocation adapter",
})
await post("/admin/v1/members", {
  userId: viewer.userId,
  roles: ["IAM_OWNER_VIEWER"],
})
const pat = await post(`/management/v1/users/${viewer.userId}/pats`, {
  expirationDate: new Date(Date.now() + 86_400_000).toISOString(),
})

await writeFile(join(output, "zitadel-viewer-token"), pat.token, {
  mode: 0o600,
})
await writeFile(
  join(output, "clients.json"),
  JSON.stringify(
    {
      issuer: idp,
      projectId: project.id,
      webClientId: web.clientId,
      webClientSecret: web.clientSecret,
      consoleClientId: consoleApp.clientId,
      studioClientId: studio.clientId,
    },
    null,
    2
  ),
  { mode: 0o600 }
)
console.log("Lab clients, mail sink and adapter user registered")
